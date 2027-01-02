use std::path::Path;
use std::str;

const BINARY_EXTENSION_LIST: &[&str] = &[
	"7z",
	"aac",
	"ai",
	"apk",
	"arrow",
	"avi",
	"avif",
	"avro",
	"bin",
	"bmp",
	"bson",
	"bz2",
	"cab",
	"cbor",
	"class",
	"crate",
	"db",
	"deb",
	"der",
	"djvu",
	"dll",
	"dmg",
	"docx",
	"dylib",
	"ear",
	"egg",
	"elf",
	"eot",
	"eps",
	"epub",
	"exe",
	"feather",
	"fit",
	"fits",
	"flac",
	"fts",
	"gem",
	"gguf",
	"gif",
	"glb",
	"gpg",
	"gz",
	"h5",
	"hdf5",
	"heic",
	"heif",
	"icns",
	"ico",
	"img",
	"iso",
	"jar",
	"jks",
	"jp2",
	"jpeg",
	"jpg",
	"jxl",
	"kdbx",
	"keystore",
	"lz4",
	"lzma",
	"m4a",
	"m4v",
	"mkv",
	"mmdb",
	"mov",
	"mp3",
	"mp4",
	"mpeg",
	"mpg",
	"msgpack",
	"msi",
	"npy",
	"npz",
	"o",
	"odp",
	"ods",
	"odt",
	"ogg",
	"onnx",
	"opus",
	"orc",
	"otf",
	"p12",
	"pam",
	"parquet",
	"pb",
	"pbm",
	"pcap",
	"pcapng",
	"pdb",
	"pdf",
	"pfx",
	"pgm",
	"pickle",
	"pkl",
	"png",
	"pnm",
	"ppm",
	"pptx",
	"ps",
	"psd",
	"pyc",
	"pyd",
	"pyo",
	"rar",
	"raw",
	"rpm",
	"safetensors",
	"sig",
	"so",
	"sqlite",
	"sqlite3",
	"swf",
	"tar",
	"tbz2",
	"tflite",
	"tgz",
	"tif",
	"tiff",
	"torrent",
	"ttc",
	"ttf",
	"txz",
	"war",
	"wasm",
	"wav",
	"webm",
	"webp",
	"whl",
	"wma",
	"wmv",
	"woff",
	"woff2",
	"xlsx",
	"xz",
	"zip",
	"zst",
];
const SIGNATURE_LIST: &[&[u8]] = &[
	b"!<arch>\n",
	b"# v2 git bundle\n",
	b"# v3 git bundle\n",
	b"%PDF-",
	b"SIMPLE  =",
];

#[must_use]
pub fn is_plain_text(content: &[u8]) -> bool {
	holds_line_text(content) && str::from_utf8(content).is_ok()
}

#[must_use]
pub(crate) fn is_line_text(path: &Path, content: &[u8]) -> bool {
	!has_binary_extension(path) && holds_line_text(content)
}

#[must_use]
pub(crate) fn is_text(path: &Path, content: &[u8]) -> bool {
	!has_binary_extension(path) && is_plain_text(content)
}

fn has_binary_extension(path: &Path) -> bool {
	path.extension().is_some_and(|extension| {
		BINARY_EXTENSION_LIST
			.iter()
			.any(|known| extension.eq_ignore_ascii_case(known))
	})
}

fn holds_line_text(content: &[u8]) -> bool {
	!SIGNATURE_LIST
		.iter()
		.any(|signature| content.starts_with(signature))
		&& !content.iter().any(|byte| is_never_text(*byte))
}

const fn is_never_text(byte: u8) -> bool {
	matches!(byte, 0x00..=0x06 | 0x0E..=0x1A | 0x1C..=0x1F | 0x7F)
}
