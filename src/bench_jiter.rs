use criterion::{black_box, Criterion};
use serde::{Deserialize, Serialize};

use crate::datasets::BorrowableData;

pub fn bench<T>(name: &'static str, c: &mut Criterion, data: &T)
where
    T: Serialize + for<'de> Deserialize<'de> + PartialEq,
{
    const BUFFER_LEN: usize = 30_000_000;

    let mut group = c.benchmark_group(format!("{}/jiter", name));

    let mut serialize_buffer = Vec::with_capacity(BUFFER_LEN);
    group.bench_function("serialize", |b| {
        b.iter(|| {
            serialize_buffer.clear();
            jiter::serde::write_to_vec(black_box(&mut serialize_buffer), black_box(&data)).unwrap();
            black_box(());
        })
    });

    let mut deserialize_buffer = Vec::new();
    jiter::serde::write_to_vec(&mut deserialize_buffer, &data).unwrap();

    group.bench_function("deserialize", |b| {
        b.iter(|| {
            black_box(jiter::serde::from_slice::<'_, T>(black_box(&deserialize_buffer)).unwrap());
        })
    });

    crate::bench_size(name, "jiter", deserialize_buffer.as_slice());

    assert!(jiter::serde::from_slice::<T>(&deserialize_buffer).unwrap() == *data);

    group.finish();
}

pub fn bench_borrowable<T>(name: &'static str, c: &mut Criterion, data: &T)
where
    T: Serialize + for<'de> Deserialize<'de> + BorrowableData,
    for<'a> T::Borrowed<'a>: Serialize + Deserialize<'a>,
{
    bench(name, c, data);

    let mut group = c.benchmark_group(format!("{}/jiter", name));

    let mut deserialize_buffer = Vec::new();
    jiter::serde::write_to_vec(&mut deserialize_buffer, &data).unwrap();
    let bdata = T::Borrowed::from(data);

    // The borrowed variant type should encode exactly the same as the owned type.
    let mut borrowed_buffer = Vec::new();
    jiter::serde::write_to_vec(&mut borrowed_buffer, &bdata).unwrap();
    assert_eq!(borrowed_buffer, deserialize_buffer);

    // The borrowed value we decode should be equivalent to the input
    assert!(jiter::serde::from_slice::<T::Borrowed<'_>>(&deserialize_buffer).unwrap() == bdata);

    group.bench_function("borrow", |b| {
        b.iter(|| {
            black_box(
                jiter::serde::from_slice::<T::Borrowed<'_>>(black_box(&deserialize_buffer))
                    .unwrap(),
            );
        })
    });

    group.finish();
}
