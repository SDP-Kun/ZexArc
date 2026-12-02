//! 解包进度回调与取消信号。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{ArchiveError, ErrorKind};

/// 解包进度接收器。
///
/// 方法只借用 `&self`，实现方自行保证线程安全（例如内部使用原子量或锁）。
pub trait ProgressSink {
    /// 开始处理一个条目，`path` 是已规范化的归档内部路径。
    fn on_entry(&self, path: &str);
    /// 新增 `n` 字节的解压输出。
    fn on_bytes(&self, n: u64);
    /// 所有条目处理完毕。
    fn on_done(&self);
}

/// 忽略全部进度事件的接收器。
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopProgress;

impl ProgressSink for NoopProgress {
    fn on_entry(&self, _path: &str) {}
    fn on_bytes(&self, _n: u64) {}
    fn on_done(&self) {}
}

/// 可克隆的取消令牌，所有克隆共享同一个取消标志。
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    /// 创建一个尚未取消的令牌。
    pub fn new() -> Self {
        Self::default()
    }

    /// 请求取消；重复调用无副作用。
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// 是否已请求取消。
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// 已取消时返回 [`ErrorKind::Cancelled`]，否则返回 `Ok(())`。
    pub fn check(&self) -> Result<(), ArchiveError> {
        if self.is_cancelled() {
            Err(ArchiveError::new(ErrorKind::Cancelled, "cancelled"))
        } else {
            Ok(())
        }
    }
}

// 编译期约束：命令层与工作线程各持有一个克隆，必须能跨线程移动与共享。
const _: fn() = || {
    fn assert_traits<T: Clone + Send + Sync>() {}
    assert_traits::<CancelToken>();
};
