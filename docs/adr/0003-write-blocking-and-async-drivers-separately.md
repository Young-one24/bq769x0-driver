# 阻塞和 async 驱动各写一份，用可叠加的 feature 启用

`Bq769x0` 和 `Bq769x0Async` 的总线访问逻辑相同，但各自手写在 `blocking.rs` 和 `asynch.rs` 中，分别由 feature `blocking`（默认）和 `async` 启用，可以同时开启。我们接受重复，换取两份都能直接读懂的代码；换算、编码等不涉及总线的逻辑仍然只有一份。

## Considered Options

- **用宏生成两份**：没有重复，但逻辑全在宏里，难读，编辑器的跳转和报错也不好用。
- **阻塞版包装 async 版**：没有重复也没有宏，但阻塞用户要理解为什么有 async，实测固件还大了约 3 KB。
- **互斥的 feature**：Cargo 会合并整个依赖树的 feature，两个依赖各选一种就无法编译。

## Consequences

修改一个驱动时必须同时修改另一个。`tests/parity.rs` 比较两者的总线传输和返回值，包括每一次传输失败的情况。
