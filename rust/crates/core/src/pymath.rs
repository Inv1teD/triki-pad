//! Повтор `math.hypot` і `math.dist` з CPython (vector_norm), щоб результати збігалися до біта.

fn dl_mul(x: f64, y: f64) -> (f64, f64) {
    let z = x * y;
    (z, x.mul_add(y, -z))
}

fn dl_fast_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    (x, (a - x) + b)
}

fn frexp_exp(x: f64) -> i32 {
    let bits = x.to_bits();
    let e = ((bits >> 52) & 0x7ff) as i32;
    if e == 0 {
        let frac = bits & ((1u64 << 52) - 1);
        (64 - frac.leading_zeros() as i32) - 1074
    } else {
        e - 1022
    }
}

fn pow2(e: i32) -> f64 {
    if e >= -1022 {
        f64::from_bits(((e + 1023) as u64) << 52)
    } else {
        f64::from_bits(1u64 << (e + 1074))
    }
}

fn vector_norm(vec: &mut [f64], max: f64, found_nan: bool) -> f64 {
    if max.is_infinite() {
        return max;
    }
    if found_nan {
        return f64::NAN;
    }
    if max == 0.0 || vec.len() <= 1 {
        return max;
    }
    let max_e = frexp_exp(max);
    if max_e < -1023 {
        for v in vec.iter_mut() {
            *v /= f64::MIN_POSITIVE;
        }
        return f64::MIN_POSITIVE * vector_norm(vec, max / f64::MIN_POSITIVE, found_nan);
    }
    let scale = pow2(-max_e);
    let (mut csum, mut frac1, mut frac2) = (1.0f64, 0.0f64, 0.0f64);
    for &v in vec.iter() {
        let x = v * scale;
        let (phi, plo) = dl_mul(x, x);
        let (shi, slo) = dl_fast_sum(csum, phi);
        csum = shi;
        frac1 += plo;
        frac2 += slo;
    }
    let mut h = (csum - 1.0 + (frac1 + frac2)).sqrt();
    let (phi, plo) = dl_mul(-h, h);
    let (shi, slo) = dl_fast_sum(csum, phi);
    csum = shi;
    frac1 += plo;
    frac2 += slo;
    let x = csum - 1.0 + (frac1 + frac2);
    h += x / (2.0 * h);
    h / scale
}

fn norm_of_abs(mut v: Vec<f64>) -> f64 {
    let mut max = 0.0f64;
    let mut nan = false;
    for x in v.iter_mut() {
        *x = x.abs();
        if x.is_nan() {
            nan = true;
        } else if *x > max {
            max = *x;
        }
    }
    vector_norm(&mut v, max, nan)
}

pub fn hypot(v: &[f64]) -> f64 {
    norm_of_abs(v.to_vec())
}

pub fn hypot2(a: f64, b: f64) -> f64 {
    hypot(&[a, b])
}

pub fn hypot3(v: [f64; 3]) -> f64 {
    hypot(&v)
}

pub fn dist3(p: [f64; 3], q: [f64; 3]) -> f64 {
    norm_of_abs(p.iter().zip(q.iter()).map(|(a, b)| a - b).collect())
}
