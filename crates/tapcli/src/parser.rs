use crate::arg::Arg;

#[derive(Debug)]
enum State {
    /// No special state.
    None,
    /// The parser is in the process of parsing a short argument.
    /// `0` is the index of the next character to process, `1` is
    /// the short argument itself.
    Short(usize, String),
    /// The parser has encountered a `--kwarg=val` and needs to emit
    /// the value next.
    LongEq(String),
    /// The parser has encountered a `--` and therefore anything and.
    /// everything shall be treated as values.
    TreatAsValues,
}

/// A command-line argument parser.
#[derive(Debug)]
pub struct Parser {
    inner: std::iter::Peekable<InnerParser>,
}

impl Parser {
    /// Create a new `Parser` from the environment.
    pub fn from_env() -> Self {
        Self::from_args(std::env::args().skip(1))
    }

    /// Create a new `Parser` from the given arguments, excluding the
    /// program name.
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Self {
        Self {
            inner: InnerParser::new(args).peekable(),
        }
    }

    /// See [std::iter::Peekable::peek]
    pub fn peek(&mut self) -> Option<&Arg> {
        self.inner.peek()
    }

    /// See [std::iter::Peekable::peek_mut]
    pub fn peek_mut(&mut self) -> Option<&mut Arg> {
        self.inner.peek_mut()
    }
}

impl Iterator for Parser {
    type Item = Arg;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

#[derive(Debug)]
struct InnerParser {
    args: std::vec::IntoIter<String>,
    state: State,
}

impl InnerParser {
    fn new(args: impl IntoIterator<Item = String>) -> Self {
        Self {
            // easier to collect and then turn back into an iterator than have to make the parsers
            // and everything that interacts with it (which is the entirety of a cli) have to
            // hardcore the concrete type themselves and then specify it or make their own commands
            // generic over the parser type as well
            args: args.into_iter().collect::<Vec<_>>().into_iter(),
            state: State::None,
        }
    }

    /// Reset state to [State::None] and parse the next argument.
    fn switch(&mut self) -> Option<<Self as Iterator>::Item> {
        self.state = State::None;

        let arg = self.args.next()?;

        if let Some(arg) = arg.strip_prefix("--") {
            // encountered `--`, treat the remaining os arguments as values
            if arg.trim().is_empty() {
                self.state = State::TreatAsValues;

                return Some(Arg::EndOfOptions);
            }

            // encountered `--key=val`
            if let Some((arg, value)) = arg.split_once('=') {
                self.state = State::LongEq(value.to_string());

                return Some(Arg::Long(arg.to_string()));
            }

            return Some(Arg::Long(arg.to_string()));
        }

        if arg.starts_with('-') {
            // the 0th char is a `-`, the next (1st) char is the first
            // short argument
            const FIRST_SHORT: usize = 1;

            let chr = arg.chars().nth(FIRST_SHORT)?;

            self.state = State::Short(FIRST_SHORT + 1, arg);

            return Some(Arg::Short(chr));
        }

        Some(Arg::Value(arg))
    }
}

impl Iterator for InnerParser {
    type Item = Arg;

    fn next(&mut self) -> Option<Self::Item> {
        Some(match self.state {
            State::None => self.switch()?,
            State::Short(ref mut idx, ref short) => {
                if let Some(chr) = short.chars().nth(*idx) {
                    // if the short string is not "exhausted" yet, ++ the
                    // pointer and return the short argument
                    *idx += 1;

                    Arg::Short(chr)
                } else {
                    // if it *is* exhausted, go on to the next os argument
                    self.switch()?
                }
            }
            State::LongEq(ref mut value) => {
                let arg = Arg::Value(std::mem::take(value));

                self.state = State::None;

                arg
            }
            State::TreatAsValues => Arg::Value(self.args.next()?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Vec<Arg> {
        Parser::from_args(args.iter().map(|arg| (*arg).to_owned())).collect()
    }

    #[test]
    fn double_dash_separates_options_from_values() {
        assert_eq!(
            parse(&["run", "--headless"]),
            [
                Arg::Value("run".to_owned()),
                Arg::Long("headless".to_owned())
            ]
        );

        assert_eq!(
            parse(&["run", "--", "--headless", "res://scene.tscn"]),
            [
                Arg::Value("run".to_owned()),
                Arg::EndOfOptions,
                Arg::Value("--headless".to_owned()),
                Arg::Value("res://scene.tscn".to_owned()),
            ]
        );
    }

    #[test]
    fn double_dash_at_the_end_is_still_emitted() {
        assert_eq!(
            parse(&["4.3", "--"]),
            [Arg::Value("4.3".to_owned()), Arg::EndOfOptions]
        );
    }

    #[test]
    fn short_and_long_options_are_split() {
        assert_eq!(
            parse(&["-abc", "--mono", "--key=value"]),
            [
                Arg::Short('a'),
                Arg::Short('b'),
                Arg::Short('c'),
                Arg::Long("mono".to_owned()),
                Arg::Long("key".to_owned()),
                Arg::Value("value".to_owned()),
            ]
        );
    }
}
