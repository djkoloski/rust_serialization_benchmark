use crate::datasets::BorrowableData;
use bincode_next::{
    config::{self, Config, FingerprintDisabled},
    BorrowDecode, Decode, Encode,
};
use criterion::{black_box, measurement::WallTime, BenchmarkGroup, Criterion};

const BUFFER_LEN: usize = 16_000_000;

fn bench_name(base: &str, variant: Option<&str>) -> String {
    match variant {
        Some(v) => format!("{base} ({v})"),
        None => base.to_string(),
    }
}

fn bench_config<T, C>(
    name: &'static str,
    group: &mut BenchmarkGroup<'_, WallTime>,
    data: &T,
    conf: C,
    variant: Option<&str>,
) where
    T: Encode + Decode<()> + PartialEq,
    C: Config<Mode = FingerprintDisabled>,
{
    let mut serialize_buffer = vec![0u8; BUFFER_LEN];
    group.bench_function(bench_name("serialize", variant), |b| {
        b.iter(|| {
            let size = bincode_next::encode_into_slice(
                black_box(data),
                black_box(serialize_buffer.as_mut_slice()),
                conf,
            )
            .unwrap();
            black_box(&serialize_buffer[..size]);
        })
    });

    let mut deserialize_buffer = vec![0u8; BUFFER_LEN];
    let size =
        bincode_next::encode_into_slice(data, deserialize_buffer.as_mut_slice(), conf).unwrap();
    let buffer = &deserialize_buffer[..size];

    group.bench_function(bench_name("deserialize", variant), |b| {
        b.iter(|| {
            black_box(
                bincode_next::decode_from_slice::<T, _>(black_box(buffer), conf)
                    .unwrap()
                    .0,
            );
        })
    });

    match variant {
        Some(v) => crate::bench_size_variant(name, "bincode-next", v, buffer),
        None => crate::bench_size(name, "bincode-next", buffer),
    }

    assert!(
        bincode_next::decode_from_slice::<T, _>(buffer, conf)
            .unwrap()
            .0
            == *data
    );
}

fn bench_borrowable_config<T, C>(
    group: &mut BenchmarkGroup<'_, WallTime>,
    data: &T,
    conf: C,
    variant: Option<&str>,
) where
    T: Encode + BorrowableData,
    for<'a> T::Borrowed<'a>: Encode + BorrowDecode<'a, ()>,
    C: Config<Mode = FingerprintDisabled>,
{
    let mut deserialize_buffer = vec![0u8; BUFFER_LEN];
    let size =
        bincode_next::encode_into_slice(data, deserialize_buffer.as_mut_slice(), conf).unwrap();
    let bdata = T::Borrowed::from(data);

    // The borrowed variant type should encode exactly the same as the owned type.
    let mut borrowed_buffer = vec![0u8; BUFFER_LEN];
    let borrowed_size =
        bincode_next::encode_into_slice(&bdata, borrowed_buffer.as_mut_slice(), conf).unwrap();
    assert_eq!(
        &borrowed_buffer[..borrowed_size],
        &deserialize_buffer[..size]
    );

    let buffer = &deserialize_buffer[..size];

    // The borrowed value we decode should be equivalent to the input.
    assert!(
        bincode_next::borrow_decode_from_slice::<T::Borrowed<'_>, _>(buffer, conf)
            .unwrap()
            .0
            == bdata
    );

    group.bench_function(bench_name("borrow", variant), |b| {
        b.iter(|| {
            black_box(
                bincode_next::borrow_decode_from_slice::<T::Borrowed<'_>, _>(
                    black_box(buffer),
                    conf,
                )
                .unwrap()
                .0,
            );
        })
    });
}

pub fn bench<T>(name: &'static str, c: &mut Criterion, data: &T)
where
    T: Encode + Decode<()> + PartialEq,
{
    let mut group = c.benchmark_group(format!("{}/bincode-next", name));
    bench_config(name, &mut group, data, config::standard(), None);
    bench_config(
        name,
        &mut group,
        data,
        config::standard().with_fixed_int_encoding(),
        Some("fixed"),
    );
    bench_config(
        name,
        &mut group,
        data,
        config::standard().with_cbor_format(),
        Some("cbor"),
    );
    group.finish();
}

pub fn bench_borrowable<T>(name: &'static str, c: &mut Criterion, data: &T)
where
    T: Encode + Decode<()> + BorrowableData,
    for<'a> T::Borrowed<'a>: Encode + BorrowDecode<'a, ()>,
{
    bench(name, c, data);

    let mut group = c.benchmark_group(format!("{}/bincode-next", name));
    bench_borrowable_config(&mut group, data, config::standard(), None);
    bench_borrowable_config(
        &mut group,
        data,
        config::standard().with_fixed_int_encoding(),
        Some("fixed"),
    );
    bench_borrowable_config(
        &mut group,
        data,
        config::standard().with_cbor_format(),
        Some("cbor"),
    );
    group.finish();
}
