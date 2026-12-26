//! PowerPoint's animation formulas: the values and `fmla` of `p:anim` (ECMA-376 Part 1,
//! 19.5.2, `ST_TLTimeAnimateValue`).
//!
//! A formula is numbers, the target's properties (`#ppt_x`, `#ppt_y`, `#ppt_w`, `#ppt_h`
//! as fractions of the slide, `#ppt_r` in degrees) as they are at rest, the same without their
//! mark (`ppt_x`) as they stand when the behaviour begins, `$` (the progress of the value being
//! formed), the constants `pi` and `e`, the operators `+ - * / ^` and the functions the
//! standard lists. `rand(x)` is `x` times a fraction the caller's [`Draws`] gives, never
//! read from a clock. Transcendental functions are `libm`'s, so a formula gives the same value on every
//! target.

use std::fmt;

/// The most nested a formula may be: parentheses, signs, powers and function calls, each a
/// level. PowerPoint's preset formulas nest two or three levels; the bound keeps a deck's
/// formula from recursing the parser, the evaluator and the drop past the stack.
pub const MAX_DEPTH: usize = 64;

/// The longest formula read, in characters. PowerPoint's preset formulas are under 100; the
/// bound keeps a chain of operators, which builds a tree as deep as it is long, within the
/// stack when it is evaluated and dropped.
pub const MAX_LENGTH: usize = 1024;

/// A formula that does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaError(pub String);

impl fmt::Display for FormulaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for FormulaError {}

/// The numbers of a shape a formula reads: its middle and its size as fractions of the slide, and its
/// turn in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

/// What a formula reads besides its own numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inputs {
    /// What the shape is at rest (`#ppt_x`).
    pub rest: Measures,
    /// What it stands at as the behaviour begins (`ppt_x`).
    pub start: Measures,
    /// `$`.
    pub progress: f64,
}

/// A source of the values `rand` returns: fractions in `[0, 1)`.
pub trait Draws {
    fn draw(&mut self) -> f64;
}

/// A parsed formula.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula(Expr);

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Number(f64),
    Var(Var),
    Neg(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(Function, Vec<Expr>),
}

impl Expr {
    /// Whether `is` holds for this or for a part of it.
    fn any(&self, is: &impl Fn(&Self) -> bool) -> bool {
        is(self)
            || match self {
                Self::Number(_) | Self::Var(_) => false,
                Self::Neg(e) => e.any(is),
                Self::Binary(_, a, b) => a.any(is) || b.any(is),
                Self::Call(_, args) => args.iter().any(|e| e.any(is)),
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Var {
    Rest(Measure),
    Start(Measure),
    Progress,
}

/// One of the [`Measures`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Measure {
    X,
    Y,
    W,
    H,
    R,
}

impl Measure {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "ppt_x" => Self::X,
            "ppt_y" => Self::Y,
            "ppt_w" => Self::W,
            "ppt_h" => Self::H,
            "ppt_r" => Self::R,
            _ => return None,
        })
    }

    fn of(self, measures: &Measures) -> f64 {
        match self {
            Self::X => measures.x,
            Self::Y => measures.y,
            Self::W => measures.w,
            Self::H => measures.h,
            Self::R => measures.r,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Function {
    Abs,
    Acos,
    Asin,
    Atan,
    Ceil,
    Cos,
    Cosh,
    Deg,
    Exp,
    Floor,
    Ln,
    Max,
    Min,
    Rad,
    Rand,
    Sin,
    Sinh,
    Sqrt,
    Tan,
    Tanh,
}

impl Function {
    fn named(name: &str) -> Option<(Self, usize)> {
        Some(match name {
            "abs" => (Self::Abs, 1),
            "acos" => (Self::Acos, 1),
            "asin" => (Self::Asin, 1),
            "atan" => (Self::Atan, 1),
            "ceil" => (Self::Ceil, 1),
            "cos" => (Self::Cos, 1),
            "cosh" => (Self::Cosh, 1),
            "deg" => (Self::Deg, 1),
            "exp" => (Self::Exp, 1),
            "floor" => (Self::Floor, 1),
            "ln" => (Self::Ln, 1),
            "max" => (Self::Max, 2),
            "min" => (Self::Min, 2),
            "rad" => (Self::Rad, 1),
            "rand" => (Self::Rand, 1),
            "sin" => (Self::Sin, 1),
            "sinh" => (Self::Sinh, 1),
            "sqrt" => (Self::Sqrt, 1),
            "tan" => (Self::Tan, 1),
            "tanh" => (Self::Tanh, 1),
            _ => return None,
        })
    }
}

impl Formula {
    /// `text` read as a formula.
    ///
    /// # Errors
    ///
    /// [`FormulaError`] when `text` is not one.
    pub fn parse(text: &str) -> Result<Self, FormulaError> {
        if text.chars().count() > MAX_LENGTH {
            return Err(FormulaError(format!(
                "a formula longer than {MAX_LENGTH} characters"
            )));
        }
        let tokens = tokens(text)?;
        let mut p = Parser {
            tokens,
            at: 0,
            depth: 0,
        };
        let expr = p.sum()?;
        if p.at != p.tokens.len() {
            return Err(FormulaError(format!("unexpected text in formula {text:?}")));
        }
        Ok(Self(expr))
    }

    /// Whether the formula calls `rand`.
    #[must_use]
    pub fn draws(&self) -> bool {
        self.0.any(&|e| matches!(e, Expr::Call(Function::Rand, _)))
    }

    /// Whether the formula reads what the shape stands at as the behaviour begins (`ppt_x`).
    #[must_use]
    pub fn follows_on(&self) -> bool {
        self.0.any(&|e| matches!(e, Expr::Var(Var::Start(_))))
    }

    /// How many numbers, properties, operators and functions the formula holds.
    pub(crate) fn parts(&self) -> usize {
        fn walk(e: &Expr) -> usize {
            1 + match e {
                Expr::Number(_) | Expr::Var(_) => 0,
                Expr::Neg(e) => walk(e),
                Expr::Binary(_, a, b) => walk(a) + walk(b),
                Expr::Call(_, args) => args.iter().map(walk).sum(),
            }
        }
        walk(&self.0)
    }

    /// The formula's value for `inputs`, `rand` drawing from `draws`.
    #[must_use]
    pub fn value(&self, inputs: &Inputs, draws: &mut dyn Draws) -> f64 {
        evaluate(&self.0, inputs, draws)
    }
}

fn evaluate(e: &Expr, i: &Inputs, d: &mut dyn Draws) -> f64 {
    match e {
        Expr::Number(n) => *n,
        Expr::Var(v) => match v {
            Var::Rest(measure) => measure.of(&i.rest),
            Var::Start(measure) => measure.of(&i.start),
            Var::Progress => i.progress,
        },
        Expr::Neg(e) => -evaluate(e, i, d),
        Expr::Binary(op, a, b) => {
            let (a, b) = (evaluate(a, i, d), evaluate(b, i, d));
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
                Op::Div => a / b,
                Op::Pow => libm::pow(a, b),
            }
        }
        Expr::Call(f, args) => {
            let a = args.first().map_or(0.0, |x| evaluate(x, i, d));
            let b = args.get(1).map_or(0.0, |x| evaluate(x, i, d));
            match f {
                Function::Abs => a.abs(),
                Function::Acos => libm::acos(a),
                Function::Asin => libm::asin(a),
                Function::Atan => libm::atan(a),
                Function::Ceil => a.ceil(),
                Function::Cos => libm::cos(a),
                Function::Cosh => libm::cosh(a),
                Function::Deg => a * 180.0 / std::f64::consts::PI,
                Function::Exp => libm::exp(a),
                Function::Floor => a.floor(),
                Function::Ln => libm::log(a),
                Function::Max => a.max(b),
                Function::Min => a.min(b),
                Function::Rad => a * std::f64::consts::PI / 180.0,
                Function::Rand => a * d.draw(),
                Function::Sin => libm::sin(a),
                Function::Sinh => libm::sinh(a),
                Function::Sqrt => libm::sqrt(a),
                Function::Tan => libm::tan(a),
                Function::Tanh => libm::tanh(a),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Var(Var),
    Name(String),
    Op(char),
    Open,
    Close,
    Comma,
}

fn tokens(text: &str) -> Result<Vec<Token>, FormulaError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            // An exponent: `1e-3`.
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    i = j;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let s: String = chars[start..i].iter().collect();
            let n = s
                .parse::<f64>()
                .map_err(|_| FormulaError(format!("not a number: {s:?}")))?;
            out.push(Token::Number(n));
        } else if c == '#' {
            let start = i + 1;
            i = start;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            let measure = Measure::named(&name)
                .ok_or_else(|| FormulaError(format!("unknown property #{name}")))?;
            out.push(Token::Var(Var::Rest(measure)));
        } else if c == '$' {
            out.push(Token::Var(Var::Progress));
            i += 1;
        } else if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            out.push(match Measure::named(&name) {
                Some(measure) => Token::Var(Var::Start(measure)),
                None => Token::Name(name),
            });
        } else {
            out.push(match c {
                '+' | '-' | '*' | '/' | '^' => Token::Op(c),
                '(' => Token::Open,
                ')' => Token::Close,
                ',' => Token::Comma,
                _ => return Err(FormulaError(format!("unexpected {c:?} in formula"))),
            });
            i += 1;
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    /// How many levels deep the parse is, counted where every nesting passes: [`Parser::unary`].
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn sum(&mut self) -> Result<Expr, FormulaError> {
        let mut left = self.product()?;
        while let Some(Token::Op(c @ ('+' | '-'))) = self.peek() {
            let op = if *c == '+' { Op::Add } else { Op::Sub };
            self.at += 1;
            let right = self.product()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn product(&mut self) -> Result<Expr, FormulaError> {
        let mut left = self.unary()?;
        while let Some(Token::Op(c @ ('*' | '/'))) = self.peek() {
            let op = if *c == '*' { Op::Mul } else { Op::Div };
            self.at += 1;
            let right = self.unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, FormulaError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(FormulaError(format!(
                "a formula nested more than {MAX_DEPTH} levels"
            )));
        }
        let expr = self.signed();
        self.depth -= 1;
        expr
    }

    fn signed(&mut self) -> Result<Expr, FormulaError> {
        match self.peek() {
            Some(Token::Op('-')) => {
                self.at += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(Token::Op('+')) => {
                self.at += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    /// `^` binds tighter than a sign and groups to the right: `2^3^2` is `2^9`.
    fn power(&mut self) -> Result<Expr, FormulaError> {
        let base = self.atom()?;
        if let Some(Token::Op('^')) = self.peek() {
            self.at += 1;
            let exponent = self.unary()?;
            return Ok(Expr::Binary(Op::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<Expr, FormulaError> {
        match self.next() {
            Some(Token::Number(n)) => Ok(Expr::Number(n)),
            Some(Token::Var(v)) => Ok(Expr::Var(v)),
            Some(Token::Open) => {
                let e = self.sum()?;
                match self.next() {
                    Some(Token::Close) => Ok(e),
                    _ => Err(FormulaError("a parenthesis is not closed".into())),
                }
            }
            Some(Token::Name(name)) => match name.as_str() {
                "pi" => Ok(Expr::Number(std::f64::consts::PI)),
                "e" => Ok(Expr::Number(std::f64::consts::E)),
                _ => {
                    let (f, arity) = Function::named(&name)
                        .ok_or_else(|| FormulaError(format!("unknown function {name}")))?;
                    if self.next() != Some(Token::Open) {
                        return Err(FormulaError(format!(
                            "{name} takes its arguments in parentheses"
                        )));
                    }
                    let mut args = vec![self.sum()?];
                    while self.peek() == Some(&Token::Comma) {
                        self.at += 1;
                        args.push(self.sum()?);
                    }
                    if self.next() != Some(Token::Close) {
                        return Err(FormulaError(format!("{name}'s arguments are not closed")));
                    }
                    if args.len() != arity {
                        return Err(FormulaError(format!(
                            "{name} takes {arity} arguments, not {}",
                            args.len()
                        )));
                    }
                    Ok(Expr::Call(f, args))
                }
            },
            other => Err(FormulaError(format!("unexpected {other:?} in formula"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Half;
    impl Draws for Half {
        fn draw(&mut self) -> f64 {
            0.5
        }
    }

    fn inputs() -> Inputs {
        Inputs {
            rest: Measures {
                x: 0.25,
                y: 0.5,
                w: 0.2,
                h: 0.4,
                r: 30.0,
            },
            start: Measures {
                x: 0.75,
                y: 0.6,
                w: 0.1,
                h: 0.3,
                r: 90.0,
            },
            progress: 0.75,
        }
    }

    fn value(text: &str) -> f64 {
        Formula::parse(text)
            .expect("reads")
            .value(&inputs(), &mut Half)
    }

    #[test]
    fn the_library_presets_read() {
        assert_eq!(value("#ppt_x"), 0.25);
        assert!((value("0-#ppt_w/2") + 0.1).abs() < 1e-12);
        assert!((value("1+#ppt_h/2") - 1.2).abs() < 1e-12);
        assert!((value("#ppt_y+.1") - 0.6).abs() < 1e-12);
    }

    #[test]
    fn a_property_without_its_mark_is_what_the_shape_stands_at() {
        for (text, stands) in [
            ("ppt_x", 0.75),
            ("ppt_y+.1", 0.7),
            ("1+ppt_w/2", 1.05),
            ("ppt_h*2", 0.6),
            ("ppt_r-#ppt_r", 60.0),
        ] {
            assert!((value(text) - stands).abs() < 1e-12, "{text}");
            assert!(Formula::parse(text).expect("reads").follows_on(), "{text}");
        }
        assert!(!Formula::parse("1+#ppt_w/2").expect("reads").follows_on());
        assert!(Formula::parse("ppt_z").is_err() && Formula::parse("#ppt_z").is_err());
    }

    #[test]
    fn operators_bind_as_in_arithmetic() {
        assert_eq!(value("1+2*3"), 7.0);
        assert_eq!(value("(1+2)*3"), 9.0);
        assert_eq!(value("2^3^2"), 512.0);
        assert_eq!(value("-2^2"), -4.0);
        assert_eq!(value("10/4-1"), 1.5);
        assert_eq!(value("1e2+1"), 101.0);
    }

    #[test]
    fn functions_constants_and_progress_read() {
        assert!((value("sin(pi/2)") - 1.0).abs() < 1e-12);
        assert_eq!(value("max(1,2)+min(3,4)"), 5.0);
        assert_eq!(value("$*4"), 3.0);
        assert_eq!(value("#ppt_r+360"), 390.0);
        assert_eq!(value("rand(2)"), 1.0);
        assert!(Formula::parse("rand(2)").expect("reads").draws());
        assert!(!Formula::parse("#ppt_x").expect("reads").draws());
    }

    #[test]
    fn a_hostile_formula_is_refused_in_bounded_time() {
        let deep = format!("{}1{}", "(".repeat(100_000), ")".repeat(100_000));
        let signs = format!("{}1", "-".repeat(100_000));
        let powers = format!("2{}", "^2".repeat(500));
        for text in [&deep, &signs, &powers] {
            assert!(Formula::parse(text).is_err());
        }
        let just = format!(
            "{}1{}",
            "(".repeat(MAX_DEPTH - 1),
            ")".repeat(MAX_DEPTH - 1)
        );
        assert_eq!(
            Formula::parse(&just)
                .expect("reads")
                .value(&inputs(), &mut Half),
            1.0
        );
        let too_deep = format!("{}1{}", "(".repeat(MAX_DEPTH), ")".repeat(MAX_DEPTH));
        assert!(Formula::parse(&too_deep).is_err());
        assert!(Formula::parse(&"-".repeat(MAX_DEPTH)).is_err());
        // A chain of operators as long as a formula may be reads and evaluates.
        let chain = format!("1{}", "+1".repeat((MAX_LENGTH - 1) / 2));
        let sum = Formula::parse(&chain)
            .expect("reads")
            .value(&inputs(), &mut Half);
        assert_eq!(sum, ((MAX_LENGTH - 1) / 2 + 1) as f64);
        assert!(Formula::parse(&format!("1{}", "+1".repeat(MAX_LENGTH))).is_err());
    }

    #[test]
    fn a_broken_formula_is_refused() {
        for bad in ["1+", "(1", "#ppt_q", "foo(1)", "max(1)", "1 2", "@"] {
            assert!(Formula::parse(bad).is_err(), "{bad}");
        }
    }
}
