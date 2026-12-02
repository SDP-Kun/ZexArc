pub mod detect;
pub mod encoding;
pub mod entry;
pub mod error;
pub mod path;
pub mod reader;

pub use entry::Entry;
pub use error::{ArchiveError, ErrorKind};
pub use path::{ArcPath, PathError};
pub use reader::ArchiveReader;
