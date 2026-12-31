# FET 只整体写入，不做读-改-写

CHG_ON 和 DSG_ON 会在故障时被 AFE 硬件清零。如果 Driver 先读 SYS_CTRL2、改一位再写回，而 AFE 恰好在读写之间因短路关断了 DSG，写回就会替 Host 把 FET 重新置为开。因此 Driver 只提供同时指定充电和放电状态的接口，由 Host 每次给出完整意图，Driver 直接写入，不提供 `enable_discharging()` 这类单独改一位的方法。

## Consequences

- SYS_CTRL2 的其余位（CC_EN 等）由 Driver 固定给出，不从芯片读取。
- 整体写入消除了 Driver 自己造成的竞态，但 Host 在故障后仍可能发出过时的意图。Driver 不检查 Fault Flag，只在文档中写明手册要求的顺序：先清除 Fault Flag，再打开 FET。
