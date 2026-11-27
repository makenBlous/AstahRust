# GoF 23 种设计模式参考表（V2 强类型结构版）

共 23 种经典模式，不多不少。下表中的角色名均为**结构槽位**，实际通过 `apply_batch` 创建 `SemanticElement` 时必须替换为对齐项目 `GlossaryTerm` 的业务类名，并绑定 `requirement_ids`。

箭头语义约定（对应 `UpsertRelation` 的 `source_id` 与 `target_id`）：
- `A —realization→ B`：`kind: "realization"`，`source_id` 为具体实现类 A，`target_id` 为接口 B；
- `A —generalization→ B`：`kind: "generalization"`，`source_id` 为子类 A，`target_id` 为抽象父类 B；
- `A —dependency→ B`：`kind: "dependency"`，`source_id` 为使用方 A，`target_id` 为被依赖方 B；
- `A —association→ B` / `A —composition→ B` / `A —aggregation→ B`：按正文关联与整体部分关系使用对应 `RelationKind`；
- 类的成员定义直接写入结构化 `attributes` / `operations` 数组，**禁止拼入 `name`**。

| 分组 | 中文名 | English | 核心意图 | 强类型类图结构（`SemanticKind` 与 `RelationKind`） |
| :--- | :--- | :--- | :--- | :--- |
| 创建型 | 单例 | Singleton | 保证一个类型只有一个实例，并提供全局唯一访问点。 | `class` 节点一个；在 `operations` 中声明静态访问方法，无多余客户节点。 |
| 创建型 | 工厂方法 | Factory Method | 由子类决定实例化哪一个产品，调用方只依赖抽象创建者与产品。 | `interface`/`abstract_class`（创建者、产品）+ `class`（具体创建者、具体产品）；具体创建者 —`generalization`/`realization`→ 创建者；具体产品 —`generalization`/`realization`→ 产品；创建者 —`dependency`→ 产品。 |
| 创建型 | 抽象工厂 | Abstract Factory | 创建一族相关或互相依赖的产品，调用方不依赖具体产品类。 | `interface`（抽象工厂、各抽象产品）+ `class`（具体工厂、各具体产品）；具体工厂 —`realization`→ 抽象工厂；具体产品 —`realization`→ 抽象产品；抽象工厂 —`dependency`→ 抽象产品。 |
| 创建型 | 建造者 | Builder | 将复杂对象的分步构建过程与最终表示分离。 | `class`（指挥者、具体建造者、产品）+ `interface`（建造者）；具体建造者 —`realization`→ 建造者；指挥者 —`association`→ 建造者；具体建造者 —`dependency`→ 产品。 |
| 创建型 | 原型 | Prototype | 通过拷贝已有实例创建新对象，避免紧耦合具体构造。 | `interface`（原型，含克隆操作）+ `class`（具体原型）；具体原型 —`realization`→ 原型。 |
| 结构型 | 适配器 | Adapter | 将已有类型的接口转换成调用方期望的另一种接口。 | `interface`（目标接口）+ `class`（适配器、被适配者）；适配器 —`realization`→ 目标接口；适配器 —`association`/`dependency`→ 被适配者（若为类适配器则 —`generalization`→ 被适配者）。 |
| 结构型 | 桥接 | Bridge | 让抽象部分与实现部分各自独立变化、互不绑死。 | `abstract_class`/`class`（抽象、细化抽象）+ `interface`（实现者）+ `class`（具体实现）；细化抽象 —`generalization`→ 抽象；具体实现 —`realization`→ 实现者；抽象 —`aggregation`→ 实现者。 |
| 结构型 | 组合 | Composite | 以树形结构表达部分与整体，使调用方一致对待二者。 | `interface`/`abstract_class`（构件）+ `class`（叶子、组合）；叶子 —`realization`/`generalization`→ 构件；组合 —`realization`/`generalization`→ 构件；组合 —`aggregation`→ 构件。 |
| 结构型 | 装饰 | Decorator | 不修改原类型源码，动态为对象叠加新职责。 | `interface`（构件）+ `class`（具体构件、具体装饰）+ `abstract_class`（装饰）；具体构件 —`realization`→ 构件；装饰 —`realization`→ 构件；具体装饰 —`generalization`→ 装饰；装饰 —`association`→ 构件。 |
| 结构型 | 外观 | Facade | 为复杂子系统提供统一的高层简化入口。 | `service`/`class`（外观）+ 多个子系统 `class`/`service`；外观 —`dependency`→ 各子系统类型。 |
| 结构型 | 享元 | Flyweight | 共享细粒度不可变对象，将外部状态留在共享对象之外。 | `class`（享元工厂、具体享元）+ `interface`（享元）；具体享元 —`realization`→ 享元；享元工厂 —`aggregation`→ 享元。 |
| 结构型 | 代理 | Proxy | 提供与真实对象相同的接口，以控制访问、缓存或鉴权。 | `interface`（主体）+ `class`（代理、真实主体）；代理 —`realization`→ 主体；真实主体 —`realization`→ 主体；代理 —`association`→ 真实主体。 |
| 行为型 | 责任链 | Chain of Responsibility | 让多个处理者依次尝试处理请求，发送者无需耦合最终处理者。 | `abstract_class`/`interface`（处理者）+ `class`（具体处理者）；具体处理者 —`generalization`/`realization`→ 处理者；处理者 —`association`→ 处理者（后继指针）。 |
| 行为型 | 命令 | Command | 将请求封装为独立对象，以便参数化、排队、审计或撤销。 | `interface`（命令）+ `class`（具体命令、调用者、接收者）；具体命令 —`realization`→ 命令；调用者 —`association`→ 命令；具体命令 —`association`→ 接收者。 |
| 行为型 | 迭代器 | Iterator | 顺序访问聚合对象内部元素，而不暴露其底层存储表示。 | `interface`（迭代器、聚合）+ `class`（具体迭代器、具体聚合）；具体迭代器 —`realization`→ 迭代器；具体聚合 —`realization`→ 聚合；聚合 —`dependency`→ 迭代器。 |
| 行为型 | 中介者 | Mediator | 用一个中介者封装一组同事对象的网状交互，消除多对多直接引用。 | `interface`（中介者）+ `abstract_class`（同事）+ `class`（具体中介者、具体同事）；具体中介者 —`realization`→ 中介者；具体同事 —`generalization`→ 同事；同事 —`association`→ 中介者。 |
| 行为型 | 备忘录 | Memento | 捕获对象内部状态快照以便回滚恢复，且不破坏封装。 | `class`（原发器、备忘录、管理者）；原发器 —`dependency`→ 备忘录；管理者 —`aggregation`→ 备忘录。 |
| 行为型 | 观察者 | Observer | 定义对象间一对多依赖，当主题状态变化时自动通知所有观察者。 | `interface`/`abstract_class`（主题、观察者）+ `class`（具体主题、具体观察者）；具体主题 —`realization`/`generalization`→ 主题；具体观察者 —`realization`→ 观察者；主题 —`association`→ 观察者。 |
| 行为型 | 状态 | State | 允许对象在内部状态改变时动态切换其行为策略类。 | `class`（上下文、具体状态）+ `interface`（状态）；具体状态 —`realization`→ 状态；上下文 —`association`→ 状态。 |
| 行为型 | 策略 | Strategy | 封装一族可互换算法，使上下文与具体算法解耦。 | `class`（上下文、具体策略）+ `interface`（策略）；具体策略 —`realization`→ 策略；上下文 —`association`→ 策略。 |
| 行为型 | 模板方法 | Template Method | 在抽象父类中固定算法骨架，子类仅重写可变步骤钩子。 | `abstract_class`（抽象模板，含骨架 `operations`）+ `class`（具体子类）；具体子类 —`generalization`→ 抽象模板。 |
| 行为型 | 访问者 | Visitor | 在不修改元素类结构的前提下，为其对象结构增加新操作。 | `interface`（访问者、元素）+ `class`（具体访问者、具体元素）；具体访问者 —`realization`→ 访问者；具体元素 —`realization`→ 元素；元素 —`dependency`→ 访问者。 |
| 行为型 | 解释器 | Interpreter | 为领域文法定义抽象语法树类型并解释执行句子。 | `interface`/`abstract_class`（抽象表达式）+ `class`（终结表达式、非终结表达式）；终结表达式 —`realization`/`generalization`→ 抽象表达式；非终结表达式 —`realization`/`generalization`→ 抽象表达式；非终结表达式 —`composition`→ 抽象表达式。 |
