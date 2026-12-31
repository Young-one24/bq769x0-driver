# bq769x0-driver

[English](README.md)

TI BQ76920 / BQ76930 / BQ76940 电池监控芯片的 `no_std` 驱动，依据
[数据手册](https://www.ti.com/lit/ds/symlink/bq76940.pdf)（SLUSBK2I）编写。
支持 [`embedded-hal`](https://docs.rs/embedded-hal) 1.0，同时提供阻塞（`Bq769x0`）
和 async（`Bq769x0Async`）两种驱动。

> **尚未经过硬件验证。** 目前只对照手册数据和模拟芯片测试过，请不要依赖它保护电池。
> 保护失效时，锂电池可能起火。

## 特点

- **保护绝不会比你要求的更宽松。** 芯片只支持离散的阈值档位，驱动会选择不晚于要求触发的
  最近一档，并返回实际生效的值；没有合适的档位就报错。
- **配置会被校验。** `init` 写入后会回读；之后如果芯片丢失了配置，`verify_config` 会发现。
- **FET 不会自己打开。** 只有调用 `set_fets` 才会打开 FET，驱动也从不自行清除故障标志。
- **只报告真实的电芯。** 即使芯片有部分输入被短接，电芯也按 1 到实际串数编号。
- 支持 CRC、均衡、热敏电阻与芯片内部温度、SHIP 模式。

驱动不负责采样节拍、通信重试、故障恢复和电量估算，这些由你的应用决定。

## 示例

见[英文 README](README.md#example)。使用 async 时启用 `async` feature，换成
`Bq769x0Async` 并加上 `.await`。

上电时芯片可能报告并非真实的故障，尤其是 BQ76930 和 BQ76940 的
`DEVICE_NOT_READY`。`init` 只报告、不清除，建议按以下流程处理：

1. 调用 `init`，此时两个 FET 都已关断。
2. 如果 `report.start` 是 `Start::Cold`，等待几秒，读取当前的故障并清除一次。不要只清除
   `report.faults`，因为启动干扰可能在 `init` 之后才出现。
3. 再等一段时间，必须**长于配置的保护延时**，否则真实故障来不及重新触发。
4. 重新读取状态。再次置位的就是真实故障；没有故障再打开 FET。

如果是 `Start::Warm`，说明芯片一直在运行，只是 MCU 重启了，此时的标志是真实的故障记录。

## 唤醒芯片

芯片上电后处于 SHIP 模式，不响应 I2C。唤醒方法是把 TS1 拉到 1 V 以上并保持 2 ms 以上。
芯片需要上升沿，所以要确保 TS1 之前是低电平。随后释放 TS1（否则无法测量热敏电阻），
等待 10 ms 再调用 `init`。`embedded-hal` 无法把引脚切换到高阻态，所以驱动不包含这一步。

## Feature

- `blocking`（默认启用）：阻塞驱动 `Bq769x0`。
- `async`：async 驱动 `Bq769x0Async`。
- `defmt`：为公开类型实现 `defmt::Format`。

两种驱动可以同时启用。只需要 async 时，可以关闭默认 feature。

最低支持的 Rust 版本为 1.85。

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT](LICENSE-MIT)。
