#[cfg(feature = "bilrost")]
pub mod bench_bilrost;
#[cfg(feature = "bin-proto")]
pub mod bench_bin_proto;
#[cfg(feature = "bincode-next")]
pub mod bench_bincode_next;
#[cfg(feature = "bitcode")]
pub mod bench_bitcode;
#[cfg(feature = "borsh")]
pub mod bench_borsh;
#[cfg(feature = "buffa")]
pub mod bench_buffa;
#[cfg(feature = "capnp")]
pub mod bench_capnp;
#[cfg(feature = "cbor4ii")]
pub mod bench_cbor4ii;
#[cfg(feature = "ciborium")]
pub mod bench_ciborium;
#[cfg(feature = "flatbuffers")]
pub mod bench_flatbuffers;
#[cfg(feature = "flexbuffers")]
pub mod bench_flexbuffers;
#[cfg(feature = "flexon")]
pub mod bench_flexon;
#[cfg(feature = "minicbor")]
pub mod bench_minicbor;
#[cfg(feature = "msgpacker")]
pub mod bench_msgpacker;
#[cfg(feature = "nanoserde")]
pub mod bench_nanoserde;
#[cfg(feature = "postcard")]
pub mod bench_postcard;
#[cfg(feature = "prost")]
pub mod bench_prost;
#[cfg(feature = "protobuf")]
pub mod bench_protobuf;
#[cfg(feature = "protobuf4")]
pub mod bench_protobuf4;
#[cfg(feature = "rkyv")]
pub mod bench_rkyv;
#[cfg(feature = "rmp-serde")]
pub mod bench_rmp_serde;
#[cfg(feature = "ron")]
pub mod bench_ron;
#[cfg(feature = "savefile")]
pub mod bench_savefile;
#[cfg(feature = "serde_json")]
pub mod bench_serde_json;
#[cfg(feature = "serde-zap")]
pub mod bench_serde_zap;
#[cfg(feature = "simd-json")]
pub mod bench_simd_json;
#[cfg(feature = "wincode")]
pub mod bench_wincode;
#[cfg(feature = "zerompk")]
pub mod bench_zerompk;
pub mod datasets;

use core::{mem, ops};

use rand::Rng;

pub trait Generate {
    fn generate<R: Rng>(rng: &mut R) -> Self;
}

impl Generate for () {
    fn generate<R: Rng>(_: &mut R) -> Self {}
}

impl Generate for bool {
    fn generate<R: Rng>(rng: &mut R) -> Self {
        rng.gen_bool(0.5)
    }
}

macro_rules! impl_generate {
    ($ty:ty) => {
        impl Generate for $ty {
            fn generate<R: Rng>(rng: &mut R) -> Self {
                rng.gen()
            }
        }
    };
}

impl_generate!(u8);
impl_generate!(u16);
impl_generate!(u32);
impl_generate!(u64);
impl_generate!(u128);
impl_generate!(usize);
impl_generate!(i8);
impl_generate!(i16);
impl_generate!(i32);
impl_generate!(i64);
impl_generate!(i128);
impl_generate!(isize);
impl_generate!(f32);
impl_generate!(f64);

macro_rules! impl_tuple {
    () => {};
    ($first:ident, $($rest:ident,)*) => {
        impl<$first: Generate, $($rest: Generate,)*> Generate for ($first, $($rest,)*) {
            fn generate<R: Rng>(rng: &mut R) -> Self {
                ($first::generate(rng), $($rest::generate(rng),)*)
            }
        }

        impl_tuple!($($rest,)*);
    };
}

impl_tuple!(T0, T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11,);

impl<T: Generate, const N: usize> Generate for [T; N] {
    fn generate<R: Rng>(rng: &mut R) -> Self {
        let mut result = mem::MaybeUninit::<Self>::uninit();
        let result_ptr = result.as_mut_ptr().cast::<T>();
        for i in 0..N {
            unsafe {
                result_ptr.add(i).write(T::generate(rng));
            }
        }
        unsafe { result.assume_init() }
    }
}

impl<T: Generate> Generate for Option<T> {
    fn generate<R: Rng>(rng: &mut R) -> Self {
        if rng.gen_bool(0.5) {
            Some(T::generate(rng))
        } else {
            None
        }
    }
}

pub fn generate_vec<R: Rng, T: Generate>(rng: &mut R, range: ops::Range<usize>) -> Vec<T> {
    let len = rng.gen_range(range);
    let mut result = Vec::with_capacity(len);
    for _ in 0..len {
        result.push(T::generate(rng));
    }
    result
}

pub fn bench_size(name: &str, lib: &str, bytes: &[u8]) {
    bench_size_inner(name, lib, None, bytes);
}

/// Like [`bench_size`], but records the size under a named variant of `lib`
/// (e.g. capnp's `packed` variant) instead of as the library's primary size,
/// matching the `serialize (variant)` naming used for timed benchmarks.
pub fn bench_size_variant(name: &str, lib: &str, variant: &str, bytes: &[u8]) {
    bench_size_inner(name, lib, Some(variant), bytes);
}

fn bench_size_inner(name: &str, lib: &str, variant: Option<&str>, bytes: &[u8]) {
    let suffix = variant.map(|v| format!(" ({v})")).unwrap_or_default();
    println!("{}/{}/size{} {}", name, lib, suffix, bytes.len());
    #[cfg(feature = "measure-compression")]
    {
        println!("{}/{}/zlib{} {}", name, lib, suffix, zlib_size(bytes));
        println!("{}/{}/zstd{} {}", name, lib, suffix, zstd_size(bytes));
        println!(
            "{}/{}/zstd_time{} {}",
            name,
            lib,
            suffix,
            bench_compression(|| zstd_size(bytes))
        );
    }
    #[cfg(feature = "output-encoded-data")]
    {
        use std::fs;
        use std::io::Write;
        use std::path::Path;

        let output_path = Path::new("./encoded-data").join(name);
        fs::create_dir_all(&output_path).expect("failed to create directory for encoded data");

        let output_file_name = if let Some(variant) = variant {
            format!("{lib}__{variant}")
        } else {
            lib.to_owned()
        };

        fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(output_path.join(output_file_name))
            .expect("failed to open output file for encoded data")
            .write_all(bytes)
            .expect("failed to write encoded data");
    }
}

#[cfg(feature = "measure-compression")]
fn bench_compression(compress: impl Fn() -> usize) -> String {
    let start = std::time::Instant::now();
    let size = compress();
    let elapsed = start.elapsed();

    let s = format!("{elapsed:.4?}");
    let (number, unit): (String, String) = s.chars().partition(|c| c.is_numeric() || *c == '.');
    let s = format!("{number} {unit}");

    let mb_per_second = ((size as f64 / 1_000_000.0) / elapsed.as_secs_f64()) as u64;
    format!("time:   [{s} {s} {s}] {mb_per_second} MB/s")
}

#[cfg(feature = "measure-compression")]
fn zlib_size(mut bytes: &[u8]) -> usize {
    let mut encoder = libflate::zlib::Encoder::new(Vec::new()).unwrap();
    std::io::copy(&mut bytes, &mut encoder).unwrap();
    encoder.finish().into_result().unwrap().len()
}

#[cfg(feature = "measure-compression")]
fn zstd_size(bytes: &[u8]) -> usize {
    zstd::stream::encode_all(bytes, 0).unwrap().len()
}
