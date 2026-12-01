//! 类成员 DSL 解析器。
//!
//! 将紧凑的 UML 成员签名字符串（如 `+placeOrder(userId: String, amount: Decimal): Order`
//! 或 `-status: OrderStatus[1] = Pending`）解析为结构化的 [`AttributeDef`] 或 [`OperationDef`]。

use crate::schema::{AttributeDef, OperationDef, ParameterDef, Visibility};
use serde::{Deserialize, Serialize};

/// 成员 DSL 解析产物。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParsedMember {
    Attribute(AttributeDef),
    Operation(OperationDef),
}

/// 解析一条类成员 DSL 字符串。
///
/// 支持规则：
/// - 前导可见性符号：`+`（Public）、`-`（Private）、`#`（Protected）、`~`（Package），省略时默认 `Public`；
/// - 含 `(...)` 识别为 [`OperationDef`]，解析参数列表 `name: Type` 与可选返回类型 `: ReturnType`（省略时默认 `"void"`）；
/// - 否则识别为 [`AttributeDef`]，支持 `name: Type[mult] = defaultVal`（类型省略时默认 `"String"`）。
pub fn parse_member_dsl(input: &str) -> Result<ParsedMember, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("成员 DSL 不能为空".to_string());
    }

    let (visibility, rest) = parse_visibility(trimmed);
    let body = rest.trim();
    if body.is_empty() {
        return Err("成员 DSL 缺少成员名称".to_string());
    }

    if body.contains('(') || body.contains(')') {
        parse_operation(visibility, body).map(ParsedMember::Operation)
    } else {
        parse_attribute(visibility, body).map(ParsedMember::Attribute)
    }
}

fn parse_visibility(input: &str) -> (Visibility, &str) {
    let mut chars = input.chars();
    match chars.next() {
        Some('+') => (Visibility::Public, chars.as_str()),
        Some('-') => (Visibility::Private, chars.as_str()),
        Some('#') => (Visibility::Protected, chars.as_str()),
        Some('~') => (Visibility::Package, chars.as_str()),
        _ => (Visibility::Public, input),
    }
}

fn parse_operation(visibility: Visibility, body: &str) -> Result<OperationDef, String> {
    let open_idx = body
        .find('(')
        .ok_or_else(|| format!("方法签名缺少左括号 `(`: `{body}`"))?;
    let close_idx = body
        .rfind(')')
        .ok_or_else(|| format!("方法签名缺少右括号 `)`: `{body}`"))?;
    if close_idx < open_idx {
        return Err(format!("方法签名括号顺序非法: `{body}`"));
    }

    let name = body[..open_idx].trim();
    if name.is_empty() {
        return Err(format!("方法签名缺少方法名: `{body}`"));
    }

    let params_str = body[open_idx + 1..close_idx].trim();
    let mut params = Vec::new();
    if !params_str.is_empty() {
        for raw_param in split_top_level_commas(params_str) {
            let p = raw_param.trim();
            if p.is_empty() {
                return Err(format!("方法签名包含空参数项: `{body}`"));
            }
            let (p_name, p_type) = match p.split_once(':') {
                Some((n, t)) => {
                    let n = n.trim();
                    let t = t.trim();
                    if n.is_empty() || t.is_empty() {
                        return Err(format!("方法参数格式非法 `{p}`，应为 `name: Type`"));
                    }
                    (n.to_string(), t.to_string())
                }
                None => (p.to_string(), "Any".to_string()),
            };
            params.push(ParameterDef {
                name: p_name,
                data_type: p_type,
            });
        }
    }

    let after_paren = body[close_idx + 1..].trim();
    let return_type = if after_paren.is_empty() {
        "void".to_string()
    } else if let Some(ret) = after_paren.strip_prefix(':') {
        let ret = ret.trim();
        if ret.is_empty() {
            return Err(format!("方法返回类型不能为空: `{body}`"));
        }
        ret.to_string()
    } else {
        return Err(format!(
            "方法签名括号后仅允许 `: ReturnType`，实际为 `{after_paren}`"
        ));
    };

    Ok(OperationDef {
        visibility,
        name: name.to_string(),
        logical_name: None,
        params,
        return_type,
        endpoint: None,
        preconditions: Vec::new(),
        postconditions: Vec::new(),
        requirement_ids: Vec::new(),
    })
}

fn parse_attribute(visibility: Visibility, body: &str) -> Result<AttributeDef, String> {
    // 先拆分可选默认值 `= defaultVal`
    let (lhs, default_value) = match body.split_once('=') {
        Some((left, right)) => {
            let def = right.trim();
            if def.is_empty() {
                return Err(format!("属性默认值 `=` 右侧不能为空: `{body}`"));
            }
            (left.trim(), Some(def.to_string()))
        }
        None => (body.trim(), None),
    };

    if lhs.is_empty() {
        return Err(format!("属性声明缺少属性名: `{body}`"));
    }

    // 再拆分可选类型声明 `: Type[mult]`
    let (name_part, type_part) = match lhs.split_once(':') {
        Some((n, t)) => (n.trim(), Some(t.trim())),
        None => (lhs.trim(), None),
    };

    if name_part.is_empty() {
        return Err(format!("属性声明缺少属性名: `{body}`"));
    }

    let (data_type, multiplicity) = match type_part {
        None => ("String".to_string(), None),
        Some(t) if t.is_empty() => {
            return Err(format!("属性类型 `:` 右侧不能为空: `{body}`"));
        }
        Some(t) => parse_type_and_multiplicity(t, body)?,
    };

    Ok(AttributeDef {
        visibility,
        name: name_part.to_string(),
        logical_name: None,
        data_type,
        multiplicity,
        default_value,
    })
}

fn parse_type_and_multiplicity(
    type_expr: &str,
    full_body: &str,
) -> Result<(String, Option<String>), String> {
    if let Some(open_bracket) = type_expr.find('[') {
        if !type_expr.ends_with(']') {
            return Err(format!("属性多重性括号未闭合: `{full_body}`"));
        }
        let base_type = type_expr[..open_bracket].trim();
        let mult = type_expr[open_bracket + 1..type_expr.len() - 1].trim();
        if base_type.is_empty() {
            return Err(format!("属性基础类型不能为空: `{full_body}`"));
        }
        if mult.is_empty() {
            return Err(format!("属性多重性 `[]` 不能为空: `{full_body}`"));
        }
        Ok((base_type.to_string(), Some(mult.to_string())))
    } else {
        Ok((type_expr.to_string(), None))
    }
}

/// 按顶层逗号切分参数列表，避免泛型类型如 `Map<String, Int>` 被错误拆分。
fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth_angle = 0usize;
    let mut depth_bracket = 0usize;
    let mut depth_paren = 0usize;
    let mut start = 0usize;

    for (idx, ch) in input.char_indices() {
        match ch {
            '<' => depth_angle += 1,
            '>' => depth_angle = depth_angle.saturating_sub(1),
            '[' => depth_bracket += 1,
            ']' => depth_bracket = depth_bracket.saturating_sub(1),
            '(' => depth_paren += 1,
            ')' => depth_paren = depth_paren.saturating_sub(1),
            ',' if depth_angle == 0 && depth_bracket == 0 && depth_paren == 0 => {
                parts.push(&input[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&input[start..]);
    parts
}
