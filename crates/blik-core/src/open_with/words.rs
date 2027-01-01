//! Who reads the words of a command, and where a file's name may stand in it (D-533).
//!
//! A name can hold whatever its maker likes, so it has to come to a place where nobody reads it as a command. Which places those
//! are is known for the programs below, by the options they have; what is not known is refused. So an option that is missing
//! here costs an entry that would have done no harm, and lets nothing through.

use super::PATH;
use std::collections::VecDeque;

const TEXT: &str = "{path} stands where a shell or another interpreter reads commands, and a file's name can hold one: give it \
                    as a word of its own behind the script or the commands, e.g. [\"sh\", \"-c\", \"tool \\\"$1\\\"\", \"sh\", \
                    \"{path}\"]";
const ALL: &str = "this program makes one text of all its words and has a shell read it, and a file's name can hold a command: \
                   start the program for the picture itself, or a script (with PowerShell behind -File)";
const WAYS: &str = "this program runs what it is given in too many ways to tell what it makes of a file's name: start the program \
                    for the picture itself, or a script of another kind, e.g. [\"sh\", \"script.sh\", \"{path}\"]";
const LAST: &str = "behind the option that names the program stands another option, and nobody can tell whose it is: write --command \
                    or --entrypoint last, right in front of the app or the image";

/// A program that runs a script, or commands that it is given as a text. Letters are its options of one letter, which may stand
/// together behind one dash; the lists are its options of more.
#[derive(Clone, Copy)]
struct Reader {
    names: &'static [&'static str],
    /// Stand alone.
    alone: &'static str,
    alone_long: &'static [&'static str],
    /// The rest of the word is their value, and there may be none.
    tail: &'static str,
    /// Have a value, in the same word or as the next one: no commands, or some behind which it wants a script all the same.
    value: &'static str,
    value_long: &'static [&'static str],
    /// Have a text of commands, or a script, in the same word or as the next one.
    text: &'static str,
    text_long: &'static [&'static str],
    /// As `text`, and no option of its own comes after it.
    last: &'static str,
    /// Words that only say what it shall do: the script comes after them.
    verbs: &'static [&'static str],
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The first word that is no option is the script; with a `c` among the options it is a text, and the word after it a name
    /// for the whole.
    Shell,
    /// The first word that is no option is the script or the text, unless an option brought one.
    Usual,
    /// The same, and each letter has a dash of its own.
    Apart,
    /// As `Usual`, and options may follow after it.
    Mixed,
    /// Only an option brings a text; other words are something else, and options may follow after them.
    Within,
}

const NO: Reader = Reader {
    names: &[],
    alone: "",
    alone_long: &[],
    tail: "",
    value: "",
    value_long: &[],
    text: "",
    text_long: &[],
    last: "",
    verbs: &[],
    kind: Kind::Usual,
};

const READERS: [Reader; 20] = [
    Reader {
        names: &[
            "sh", "bash", "rbash", "dash", "ash", "hush", "zsh", "ksh", "rksh", "oksh", "mksh",
            "pdksh", "yash",
        ],
        // no T: for one of them it has a value
        alone: "abcefhiklmnprstuvxBCEHP",
        alone_long: &[
            "--login",
            "--noprofile",
            "--norc",
            "--posix",
            "--restricted",
            "--verbose",
        ],
        value: "oO",
        value_long: &["--rcfile", "--init-file"],
        kind: Kind::Shell,
        ..NO
    },
    Reader {
        // the text comes right behind its option, and options go on after it
        names: &["csh", "tcsh"],
        alone: "efvxVX",
        text: "c",
        kind: Kind::Apart,
        ..NO
    },
    Reader {
        names: &["fish"],
        alone: "ilnNP",
        alone_long: &[
            "--interactive",
            "--login",
            "--no-config",
            "--no-execute",
            "--private",
        ],
        // behind commands for its start it still wants a script
        value: "dfopC",
        value_long: &[
            "--debug",
            "--debug-output",
            "--features",
            "--init-command",
            "--profile",
        ],
        text: "c",
        text_long: &["--command"],
        ..NO
    },
    Reader {
        names: &["elvish", "xonsh"],
        value: "c",
        ..NO
    },
    Reader {
        names: &["su", "runuser", "sg"],
        alone: "flmpP",
        alone_long: &["--login", "--preserve-environment", "--pty"],
        value: "gGsw",
        value_long: &["--group", "--supp-group", "--shell"],
        text: "c",
        text_long: &["--command", "--session-command"],
        kind: Kind::Within,
        ..NO
    },
    Reader {
        names: &["script"],
        alone: "aefq",
        alone_long: &["--append", "--flush", "--quiet", "--return"],
        text: "c",
        text_long: &["--command"],
        kind: Kind::Within,
        ..NO
    },
    Reader {
        names: &["python", "pythonw", "pypy", "py"],
        alone: "bBdEiIOPqsSuvx0123456789.",
        value: "WX",
        last: "cm",
        ..NO
    },
    Reader {
        names: &["perl"],
        // no a, n, p, i, F: with them it opens each file by its name, and a name that ends in `|` is a command then
        alone: "clsStTuUvwWX0123456789",
        value: "ImM",
        text: "eE",
        ..NO
    },
    Reader {
        names: &["ruby"],
        alone: "aclnpsSvwW0123456789",
        alone_long: &["--jit", "--verbose", "--yjit"],
        tail: "iF",
        value: "CEIr",
        text: "e",
        ..NO
    },
    Reader {
        names: &["node", "nodejs"],
        alone: "c",
        alone_long: &[
            "--check",
            "--no-deprecation",
            "--no-warnings",
            "--trace-warnings",
        ],
        value: "rC",
        value_long: &["--conditions", "--import", "--loader", "--require"],
        text: "ep",
        text_long: &["--eval", "--print", "-pe"],
        verbs: &["debug", "inspect"],
        kind: Kind::Apart,
        ..NO
    },
    Reader {
        names: &["lua", "luajit"],
        alone: "iEvW",
        tail: "O",
        value: "ejl",
        ..NO
    },
    Reader {
        names: &["php"],
        alone: "nqCH",
        alone_long: &["--no-header", "--no-php-ini"],
        value: "cdz",
        value_long: &["--define", "--php-ini"],
        text: "rBREfF",
        text_long: &[
            "--file",
            "--process-begin",
            "--process-code",
            "--process-end",
            "--process-file",
            "--run",
        ],
        ..NO
    },
    Reader {
        // the others pass over an option they do not know and go on, so only what all of them have
        names: &["awk", "mawk", "nawk", "original-awk"],
        value: "Fv",
        text: "f",
        ..NO
    },
    Reader {
        names: &["gawk"],
        alone: "bcMnNOPrsS",
        alone_long: &["--posix", "--sandbox", "--traditional"],
        value: "Fvi",
        value_long: &["--assign", "--field-separator", "--include"],
        text: "ef",
        text_long: &["--file", "--source"],
        last: "E",
        ..NO
    },
    Reader {
        names: &["sed", "gsed"],
        alone: "nErsuz",
        alone_long: &[
            "--in-place",
            "--null-data",
            "--posix",
            "--quiet",
            "--regexp-extended",
            "--sandbox",
            "--separate",
            "--silent",
            "--unbuffered",
        ],
        // the one of the BSDs takes the next word for the ending of its copy
        tail: if cfg!(target_os = "macos") { "" } else { "i" },
        value: if cfg!(target_os = "macos") {
            "liI"
        } else {
            "l"
        },
        value_long: &["--line-length"],
        text: "ef",
        text_long: &["--expression", "--file"],
        kind: Kind::Mixed,
        ..NO
    },
    Reader {
        names: &["tclsh", "wish"],
        ..NO
    },
    Reader {
        names: &["expect"],
        alone: "dinN",
        value: "c",
        text: "fb",
        ..NO
    },
    Reader {
        names: &["julia"],
        alone: "iq",
        alone_long: &["--quiet"],
        value: "CJLpt",
        value_long: &["--load", "--procs", "--sysimage", "--threads"],
        text: "eE",
        text_long: &["--eval", "--print"],
        ..NO
    },
    Reader {
        names: &["rscript"],
        alone_long: &[
            "--no-environ",
            "--no-init-file",
            "--no-restore",
            "--no-save",
            "--no-site-file",
            "--vanilla",
            "--verbose",
        ],
        text: "e",
        ..NO
    },
    Reader {
        names: &["osascript"],
        alone: "i",
        value: "ls",
        text: "e",
        ..NO
    },
];

/// Programs that make one text of all the words behind their name.
const ALL_ONE: [&str; 24] = [
    "adb",
    "autossh",
    "awesome-client",
    "byobu",
    "cmd",
    "gmake",
    "hyprctl",
    "i3-msg",
    "just",
    "make",
    "mosh",
    "parallel",
    "plink",
    "riverctl",
    "rsh",
    "screen",
    "spawn-sh",
    "ssh",
    "swaymsg",
    "tmux",
    "viddy",
    "watch",
    "wsl",
    "wt",
];

/// Programs that run what they are given in so many ways (a subcommand, a name in a project's file, a text) that none is gone into.
const MANY_WAYS: [&str; 16] = [
    "bun", "bunx", "cscript", "deno", "gjs", "ipython", "mshta", "npm", "npx", "nu", "osh", "pnpm",
    "qjs", "wscript", "yarn", "ysh",
];

/// Options that many programs have in front of a command or a text of commands. Behind one of them the picture has to be a word
/// of its own, and right behind it even that is a command; only `-c` is often something else.
const TEXTS: [&str; 10] = [
    "-c",
    "/c",
    "/k",
    "-e",
    "-command",
    "-eval",
    "--eval",
    "--command",
    "--execute",
    "--run",
];

/// Options that name the program to start and have something else behind it first, as the app in `flatpak run --command sh APP` and
/// the image in `podman run --entrypoint sh IMAGE`. Not behind every option: `timeout --foreground sh script.sh` starts `sh` as it
/// stands there (T-644).
const GIVES: [&str; 2] = ["--command", "--entrypoint"];

/// What names a program.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Itself,
    /// An option has it as its value (`--title=sh`), so what follows may be another program's.
    Option,
    /// One of [`GIVES`]: an app or an image comes next.
    Given,
}

/// What an option is to a [`Reader`].
enum Is {
    Alone,
    /// The next word is its value.
    Value,
    /// It brought a text, or the next word is one.
    Text(bool),
    /// The next word is a text, and what comes then is the text's.
    Last,
    Unknown,
}

/// A program of the tables, by what is asked of the words behind its name.
#[derive(Clone, Copy)]
enum Known {
    AllOne,
    ManyWays,
    PowerShell,
    Env,
    Reader(&'static Reader),
}

/// The program of the tables that is called `name`. The only place that knows all of them.
fn known(name: &str) -> Option<Known> {
    Some(match name {
        "env" => Known::Env,
        "powershell" => Known::PowerShell,
        _ if name.starts_with("pwsh") => Known::PowerShell,
        _ if ALL_ONE.contains(&name) => Known::AllOne,
        _ if MANY_WAYS.contains(&name) => Known::ManyWays,
        _ => Known::Reader(reader(name)?),
    })
}

/// The program of the tables that `word` may start where it is taken for something else. One's own script may be called `script`.
fn program(word: &str) -> Option<Known> {
    let (name, option) = named(word);
    let folder = word.rsplit(['/', '\\']).nth(1);
    let own = name == "script" && folder.is_some_and(|f| !f.ends_with("bin"));
    // `-I/usr/lib/perl` names a folder
    let folder_of = word.starts_with("-I") || word.starts_with("-L");
    let none = own || option && folder_of && !word.contains('=');
    known(&name).filter(|_| !none)
}

/// Which programs' names are no doubt where a word is passed over.
#[derive(Clone, Copy, PartialEq)]
enum Free {
    No,
    /// A text has come that uses the words behind it, and the first of them is a name for the whole, often the shell's own.
    Shells,
    /// The word is an image or an app, and there are images called `python`.
    Readers,
}

/// The words that are still to be read. Behind an option's value that is called like a shell (`--title sh`) the next word is the
/// program, and not that shell's script. So whoever passes over a word asks first whether it is one of the programs here, and
/// there is no other way to take a word than these functions (T-647).
struct Words(VecDeque<String>);

impl Words {
    /// The next word, for the loop that asks what it is.
    fn next(&mut self) -> Option<String> {
        self.0.pop_front()
    }

    fn front(&self) -> Option<&str> {
        self.0.front().map(|w| &**w)
    }

    /// Whether the picture is still to come.
    fn has_picture(&self) -> bool {
        self.0.iter().any(|w| w.contains(PATH))
    }

    /// Passes over the next word, if there is one. `false` when it has the picture in it, or may be a program that is not `free`.
    fn pass(&mut self, free: Free) -> bool {
        let Some(word) = self.front() else {
            return true;
        };
        let fine = match program(word) {
            None => true,
            Some(Known::Reader(r)) => match free {
                Free::No => false,
                Free::Shells => r.kind == Kind::Shell,
                Free::Readers => true,
            },
            Some(_) => false,
        };
        let fine = fine && !word.contains(PATH);
        if fine {
            self.0.pop_front();
        }
        fine
    }

    /// Passes over the value of an option. `false` as for [`Words::pass`], and when it may be an option.
    fn value(&mut self) -> bool {
        !self.front().is_some_and(is_option) && self.pass(Free::No)
    }

    /// Passes over a text of commands, and says which names may come behind it. With a `$` in it, it is a text for sure and uses
    /// the words behind it; without one it may be anything. `None` as for [`Words::pass`].
    fn text(&mut self) -> Option<Free> {
        let uses = |w: &str| w.contains('$') && !w.contains(PATH);
        if self.front().is_some_and(uses) {
            self.0.pop_front();
            return Some(Free::Shells);
        }
        self.pass(Free::No).then_some(Free::No)
    }

    /// Passes over the name that may stand behind a shell's text. One with an option behind it is a program, and stays.
    fn name(&mut self, free: Free) -> bool {
        let program = self.0.get(1).is_some_and(|w| is_option(w));
        let picture = self.front().is_some_and(|w| w.contains(PATH));
        program || picture || self.pass(free)
    }

    /// Passes over the settings (`A=1`) in front of a command. `false` when one has the picture in it, or may be a program in a
    /// folder with such a name.
    fn settings(&mut self) -> bool {
        while let Some((name, _)) = self.front().and_then(|w| w.split_once('=')) {
            if is_option(name) {
                break;
            }
            if name.contains(['/', '\\']) || self.front().is_some_and(|w| w.contains(PATH)) {
                return false;
            }
            self.0.pop_front();
        }
        true
    }

    /// Puts the words of `text`, or of the next word when it is empty, in front of the others. `false` when the picture is in it,
    /// or signs of its own: with them it is a small language.
    fn take_apart(&mut self, text: &str) -> bool {
        let next = text.is_empty().then(|| self.front().unwrap_or_default());
        let text = next.unwrap_or(text).to_string();
        if text.contains(PATH) || text.contains(['\'', '"', '\\', '$', '#']) {
            return false;
        }
        if next.is_some() {
            self.0.pop_front();
        }
        for w in text.split_whitespace().rev() {
            self.0.push_front(w.to_string());
        }
        true
    }
}

/// Why an entry with these words is not taken: a shell or another interpreter would read the name of the picture, or it is not
/// known that none does (D-530, D-532, D-533). `None` when each file is handed over as a word that nobody reads as a command.
pub fn text_fault(argv: &[String]) -> Option<&'static str> {
    let mut words = Words(argv.iter().cloned().collect());
    // as it is started: the picture comes last when no word names it
    if !words.has_picture() {
        words.0.push_back(PATH.to_string());
    }
    let left = |words: &Words, why| words.has_picture().then_some(why);
    // whether the picture has to be a word of its own by now, and whether the word before says that a command comes
    let (mut longer, mut comes) = (false, false);
    // whether the word before gives this one as a program
    let mut given = false;
    while let Some(word) = words.next() {
        let flag = word.to_ascii_lowercase();
        let option = flag.split('=').next().unwrap_or_default();
        let texts = TEXTS.contains(&option);
        if word.contains(PATH) && (comes || texts || word != PATH && (longer || !plain(&word))) {
            return Some(TEXT);
        }
        longer |= texts;
        comes = texts && flag != "-c" && !flag.contains('=');
        let (name, valued) = named(&word);
        let by = match (GIVES.contains(&option) && valued || given, valued) {
            (true, _) => By::Given,
            (false, true) => By::Option,
            (false, false) => By::Itself,
        };
        given = GIVES.contains(&&*flag);
        match known(&name) {
            None => {}
            Some(Known::AllOne) => return left(&words, ALL),
            Some(Known::ManyWays) => return left(&words, WAYS),
            // named by an option, they have their words behind something else
            Some(Known::PowerShell) => {
                if by != By::Itself || !powershell(&mut words) {
                    return left(&words, ALL);
                }
            }
            Some(Known::Env) => {
                if by != By::Itself || !env(&mut words) {
                    return left(&words, TEXT);
                }
            }
            Some(Known::Reader(r)) => {
                if by != By::Itself && words.front().is_some_and(is_option) {
                    return left(&words, LAST);
                }
                let Some(text) = r.read(&mut words, by) else {
                    return left(&words, TEXT);
                };
                longer |= text || r.kind == Kind::Shell;
                comes = false;
            }
        }
    }
    None
}

/// Whether what stands beside the picture in `word` can be no more than an option's name or the beginning of an address.
fn plain(word: &str) -> bool {
    word.replace(PATH, "")
        .chars()
        .all(|c| c.is_alphanumeric() || "-_.,:/\\=#@%+~?&".contains(c))
}

/// The name of the program that `word` may be, and whether an option gives it (`--command=sh`, or `-esh` and `-e/usr/bin/sh`, where
/// it is written onto an option of one letter).
fn named(word: &str) -> (String, bool) {
    let option = is_option(word);
    let word = match word.rsplit_once('=') {
        Some((_, value)) if option => value,
        None if option && !word.starts_with("--") => {
            let mut onto = word.chars();
            onto.by_ref().take(2).for_each(drop);
            onto.as_str()
        }
        _ => word,
    };
    let name = word.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    (name.to_string(), option)
}

/// The reader that is called `name`, one with its version behind it too: python3.14, luajit-2.1.
fn reader(name: &str) -> Option<&'static Reader> {
    let versioned = |rest: &str| {
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        rest.starts_with(|c: char| c.is_ascii_digit())
    };
    let is = |n: &&str| {
        name.strip_prefix(n)
            .is_some_and(|rest| rest.is_empty() || versioned(rest))
    };
    READERS.iter().find(|r| r.names.iter().any(is))
}

fn is_option(word: &str) -> bool {
    word.len() > 1 && word.starts_with(['-', '+'])
}

impl Reader {
    /// What `word` is, by whole names and single letters. An option of more letters that is not listed is known by its value
    /// alone: no matter what it is for, the value is in the word.
    fn option(&self, word: &str) -> Is {
        let apart = self.kind == Kind::Apart && word.chars().nth(2).is_some();
        if word.starts_with("--") || apart {
            let (name, value) = word
                .split_once('=')
                .map_or((word, None), |(n, v)| (n, Some(v)));
            return if self.text_long.contains(&name) {
                Is::Text(value.is_some())
            } else if value.is_some() || self.alone_long.contains(&name) {
                Is::Alone
            } else if self.value_long.contains(&name) {
                Is::Value
            } else {
                Is::Unknown
            };
        }
        let mut letters = word.chars();
        letters.next();
        while let Some(c) = letters.next() {
            let more = !letters.as_str().is_empty();
            if self.text.contains(c) {
                return Is::Text(more);
            }
            if self.last.contains(c) {
                return if more { Is::Text(true) } else { Is::Last };
            }
            if self.value.contains(c) {
                // shells take the next word all the same and go on with the letters
                return match (more, self.kind) {
                    (false, _) => Is::Value,
                    (true, Kind::Shell) => Is::Unknown,
                    (true, _) => Is::Alone,
                };
            }
            if self.tail.contains(c) {
                return Is::Alone;
            }
            if !self.alone.contains(c) {
                return Is::Unknown;
            }
        }
        Is::Alone
    }

    /// Goes through the words behind the program's name up to where it reads no more commands, and says whether an option brought
    /// some. `None` when the picture stands before that, or when it is not known where that is.
    fn read(&self, words: &mut Words, by: By) -> Option<bool> {
        // whether a text or a script has come, whether the next word that is no option is a text, and whether options may come
        let (mut seen, mut text, mut options) = (false, false, true);
        // which names are no doubt: of the image at first, then behind a text
        let mut free = match by {
            By::Given => Free::Readers,
            _ => Free::No,
        };
        loop {
            let Some(word) = words.front().map(String::from) else {
                return Some(seen || text);
            };
            let option = options && is_option(&word);
            if word.contains(PATH) {
                if option || !seen || word != PATH {
                    return None;
                }
                if !matches!(self.kind, Kind::Mixed | Kind::Within) {
                    return Some(true);
                }
                words.next();
                continue;
            }
            if text && !option {
                // behind a shell's text comes a name for it
                let free = words.text()?;
                return words.name(free).then_some(true);
            }
            if !words.pass(free) {
                return None;
            }
            if options && word == "--" && self.kind == Kind::Within {
                // `script` makes one text of what follows
                return None;
            }
            if options && word == "--" || word == "-" && self.kind != Kind::Within {
                options = false;
                continue;
            }
            if option {
                text |= self.kind == Kind::Shell && !word.starts_with("--") && word.contains('c');
                match self.option(&word) {
                    Is::Alone => {}
                    Is::Value if words.value() => {}
                    Is::Text(true) => {
                        seen = true;
                        free = if word.contains('$') {
                            Free::Shells
                        } else {
                            Free::No
                        };
                    }
                    // an option instead of the text: then the text is this one, or there is none
                    Is::Text(false) if !words.front().is_some_and(is_option) => {
                        seen = true;
                        free = words.text()?;
                    }
                    Is::Last => return words.text().map(|_| true),
                    Is::Value | Is::Text(false) | Is::Unknown => return None,
                }
                continue;
            }
            if free == Free::Readers {
                free = Free::No;
            }
            let nothing = word.is_empty() || !seen && self.verbs.contains(&&*word);
            if nothing || self.kind == Kind::Within || by != By::Itself && !seen {
                continue;
            }
            if self.kind == Kind::Mixed {
                seen = true;
                continue;
            }
            return Some(seen);
        }
    }
}

/// Goes through the options and the settings behind `env` up to the program that it starts; `-S` is taken apart, its words go
/// back into `words`. `false` as for [`Reader::read`].
fn env(words: &mut Words) -> bool {
    const ALONE: [&str; 7] = [
        "--block-signal",
        "--debug",
        "--default-signal",
        "--ignore-environment",
        "--ignore-signal",
        "--list-signal-handling",
        "--null",
    ];
    const VALUE: [&str; 4] = ["--argv0", "--chdir", "--env0-from", "--unset"];
    loop {
        if !words.settings() {
            return false;
        }
        let word = match words.front() {
            Some(w) if w.contains(PATH) => return false,
            Some(w) if is_option(w) || w == "-" => w.to_string(),
            _ => return true,
        };
        if !words.pass(Free::No) {
            return false;
        }
        if word == "--" {
            // settings may follow, and no option
            let fits = |w: &str| !is_option(w) && !w.contains(PATH);
            return words.settings() && words.front().is_none_or(fits);
        }
        if word == "-" {
            continue;
        }
        let mut apart = None;
        if word.starts_with("--") {
            let (name, value) = word
                .split_once('=')
                .map_or((&*word, None), |(n, v)| (n, Some(v)));
            match value {
                _ if name == "--split-string" => apart = Some(value.unwrap_or_default()),
                // part of a name will do for it, and this one has commands
                _ if "--split-string".starts_with(name) => return false,
                Some(_) => {}
                None if ALONE.contains(&name) => {}
                None if VALUE.contains(&name) && words.value() => {}
                None => return false,
            }
        } else {
            let mut letters = word.chars();
            letters.next();
            while let Some(c) = letters.next() {
                let rest = letters.as_str();
                match c {
                    'i' | '0' | 'v' => continue,
                    'u' | 'C' | 'a' if !rest.is_empty() || words.value() => {}
                    'S' => apart = Some(rest),
                    _ => return false,
                }
                break;
            }
        }
        if apart.is_some_and(|text| !words.take_apart(text)) {
            return false;
        }
    }
}

/// Goes through the words behind PowerShell's name up to the end of a script's name behind `-File`: what follows is the script's,
/// each word as it is. `false` for all else, where PowerShell makes one text of the words.
fn powershell(words: &mut Words) -> bool {
    while let Some(word) = words.front().map(str::to_ascii_lowercase) {
        let goes_on = match &*word {
            "-noprofile" | "-nologo" | "-noninteractive" | "-noexit" | "-sta" | "-mta" => {
                words.pass(Free::No)
            }
            "-executionpolicy" | "-windowstyle" => words.pass(Free::No) && words.value(),
            "-file" => return words.pass(Free::No) && words.value(),
            _ => false,
        };
        if !goes_on {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split('|').map(String::from).collect()
    }

    /// The lines, and those with `--command=x` or `--entrypoint=x` with the value as a word of its own too: what is said of one
    /// has to hold for the other (auditer 5d5136a7, T-644).
    fn in_two_words<'a>(lines: &'a [&str]) -> impl Iterator<Item = String> + 'a {
        let apart = |l: &&str| {
            GIVES.iter().fold(l.to_string(), |l, o| {
                l.replace(&format!("{o}="), &format!("{o}|"))
            })
        };
        let more = lines.iter().map(apart).zip(lines).filter(|(a, l)| a != *l);
        lines
            .iter()
            .map(|l| l.to_string())
            .chain(more.map(|(a, _)| a))
    }

    /// auditer ac8c7163 (T-639): a file called `$(command).jpg` is a name, and never a command.
    #[test]
    fn a_shell_never_reads_the_name_of_a_file() {
        let read = [
            "sh|-c|tool '{path}'",
            "/usr/bin/bash|-lc|tool {path}",
            "sh|-c|{path}",
            "sh|-c",
            "env|A=1|zsh|-c|{path}",
            "sh|script.sh|--file={path}",
            "python|-c|print('{path}')",
            "perl|-e|print '{path}'",
            "foot|-e|sh|-c|tool {path}",
            "flatpak|run|--command=sh|org.x.App|-c|tool {path}",
            "cmd|/c|start||{path}",
            "cmd|/c|tool|-file|{path}",
            "C:\\Windows\\System32\\CMD.EXE|/K|tool {path}",
            "powershell|-Command|tool|{path}",
            "pwsh.exe|tool|{path}",
            // D-532: options written together, and more of them in front of the text
            "env|bash|-ce|tool '{path}'",
            "sh|-ce|{path}",
            "sh|-c|-e|{path}",
            "sh|-c|--|{path}",
            "sh|-co|errexit|{path}",
            "bash|-o|errexit|-c|{path}",
            "bash|--rcfile|x|-ec|{path}",
            "fish|--command|{path}",
            "su|-c|{path}",
            "su|somebody|-c|{path}",
            "flatpak|run|--command=sh|org.x.App|-c|{path}",
            "python|-c|{path}",
            "python|-Ic|print('{path}')",
            "perl|-ne|print '{path}'",
            "perl|-w|-e|{path}",
            "ruby|-ne|puts '{path}'",
            "node|-p|'{path}'",
            "perl5.40|-e{path}",
            "awk|BEGIN{print \"{path}\"}",
            "sed|-n|w {path}",
            "sed|{path}",
            "gnome-terminal|--command=tool {path}",
            "nix-shell|-p|tool|--run|tool {path}",
            "tmux|new-window|tool {path}",
            // env takes a text apart
            "env|-S|sh -c 'tool {path}'",
            "env|-S|tool {path}",
            "env|-S|sh -c|{path}",
            "env|-S|sh -c",
            "env|-Ssh -c|{path}",
            "env|-vS|sh -c|{path}",
            "env|-i|-u|HOME|-S|A=1 sh -c|{path}",
            "env|--split-string=sh -c|{path}",
            "env|--split|sh -c|{path}",
            "/usr/bin/env|--split-string|tool {path}",
            // cmd and PowerShell, and what else makes one text of all words
            "cmd|/s/c|tool|{path}",
            "cmd|/V:ON/C|tool|{path}",
            "cmd|/r|tool|{path}",
            "cmd|/ctool|{path}",
            "powershell|-Command|Show-Pic|-File|{path}",
            "powershell|Show-Pic|-File|{path}",
            "powershell|-NoProfile|-Command|a|-File|b.ps1|{path}",
            "powershell|{path}",
            "ssh|host|tool|{path}",
            "watch|tool|{path}",
            "swaymsg|exec|tool|{path}",
            // D-533: an option by another name, and one that is not known
            "env|--ignore-environment|sh|-c|tool '{path}'",
            "env|--ignore-envir|sh|-c|{path}",
            "env|--no-such-option|tool|{path}",
            "env|-u|sh|-c|{path}",
            "env|-i|-|A=1|--|B=2|sh|-c|{path}",
            "env|-S|sh -c 'exec \"$@\"' x|{path}",
            "env|{path}",
            "node|--print|'{path}'",
            "node|--print|{path}",
            "node|--print='{path}'",
            "node|--print={path}",
            "node|-p|-e|{path}",
            "node|-pe|{path}",
            "node|-p|--|{path}",
            "node|-e|1|-i|{path}",
            "ruby|-WI|1|{path}",
            "fish|-C|echo|{path}",
            "expect|-f|tool.exp|-c|{path}",
            "luajit|-j|off|{path}",
            "mksh|-T|tty|-c|{path}",
            "perl|-ne|print|{path}",
            "perl|-i.bak|-e|1|{path}",
            "node|inspect|{path}",
            "script|-c|tool|log|--|tool|{path}",
            "deno|task|view|{path}",
            "deno|run|tool.ts|{path}",
            "npm|run|view|--|{path}",
            "nu|tool.nu|{path}",
            "node|--experimental-something|{path}",
            "bun|--print|{path}",
            "bun|run|{path}",
            "bun|exec|{path}",
            "deno|eval|{path}",
            "deno|eval|-p|{path}",
            "php|--process-begin|{path}",
            "php|--process-code|echo '{path}';",
            "php|--process-end={path}",
            "php|-B|{path}",
            "nu|--commands|{path}",
            "fish|-C|{path}",
            "fish|-c|echo|-c|{path}",
            "csh|-c|echo|-c|{path}",
            "tcsh|-cc|echo|{path}",
            "tcsh|--norc|x|-c|{path}",
            "sed|-n|p|-e|{path}",
            "awk|-e|1|{path}",
            "mawk|-r|on|{path}",
            "original-awk|--file=tool.awk|{path}",
            "gawk|--source|{path}",
            "gawk-5.3.2|{path}",
            "python3.14t|-c|{path}",
            "luajit-2.1.0-beta3|-e|{path}",
            "py|-3|-c|{path}",
            "expect|-c|{path}",
            "julia|-E|{path}",
            "Rscript|-e|{path}",
            "osascript|-e|{path}",
            "sh|-c|exec \"$0\" \"$@\"|bash|-c|{path}",
            // the picture would be the script itself
            "sh|{path}",
            "bash|-x|{path}",
            "bash|--no-such-option|{path}",
            "python|{path}",
            "python|-m|{path}",
            "lua|-e|x=1|{path}",
            "expect|-c|set x 1|{path}",
            "flatpak|run|--command=python|org.x.App|{path}",
            // a text that only the program knows, and the words of a whole command
            "tool|do '{path}'",
            "tool|a;{path}",
            "tool|$(x {path})",
            "tool|--run|{path}",
            "tmux|new-window|{path}",
            "tmux|new-window|tool|{path}",
            "make|view|FILE={path}",
            "wsl|tool|{path}",
            "wt|tool|{path}",
            "adb|shell|tool|{path}",
            // T-644: the program is the value of an option, in one word or in two, or only looks like one
            "podman|run|--entrypoint=sh|IMAGE|-c|{path}",
            "podman|run|--entrypoint=/bin/sh|IMAGE|-c|tool {path}",
            "podman|run|--entrypoint=python|IMAGE|{path}",
            "flatpak|run|--command=env|org.x.App|-S|sh -c|{path}",
            "flatpak|run|--command=env|org.x.App|-Ssh -c|{path}",
            "podman|run|--entrypoint=pwsh|IMAGE|-File|{path}",
            "xterm|-T|sh|-e|sh|-c|{path}",
            "foot|--title|sh|/bin/sh|-c|{path}",
            "foot|--title|python|env|-S|sh -c|{path}",
            "uv|run|--python|python3|sh|{path}",
            "distrobox|enter|-n|sh|--|sh|{path}",
            "systemd-run|-u|sh|script|-c|{path}",
            "powershell|-File|{path}",
            "powershell|-ExecutionPolicy|-Command|-File|{path}",
            // T-647: a program where an interpreter would have its script, its text, a name or a file
            "foot|--title|sh|ssh|host|tool|{path}",
            "xterm|-T|sh|-e|ssh|host|tool|{path}",
            "uv|run|--python|python3|just|view|{path}",
            "systemd-run|-u|sh|watch|tool|{path}",
            "xterm|-T|perl|-e|ssh|host|tool|{path}",
            "xterm|-T|perl|-e|nice|ssh|host|tool|{path}",
            "foot|-T|sed|-e|nice|ssh|host|tool|{path}",
            "foot|-T|su|-c|x|ssh|host|tool|{path}",
            "foot|-T|sh|-c|x|ssh|host|tool|{path}",
            "foot|-T|sh|-c|x|bash|{path}",
            "foot|-T|sh|--run=ssh|host|tool|{path}",
            "foot|-T|env|/opt/a=b/ssh|host|{path}",
            "foot|--title=sh|perl|-n|x|{path}",
            "systemd-run|-u|sh|/usr/bin/script|-c|{path}",
            "sh|-c|\"$0\" \"$@\"|ssh|host|tool|{path}",
            // an option behind a name that an option gives
            "podman|run|--entrypoint=perl|-e|A=1|IMAGE|{path}",
            "podman|run|--entrypoint=sh|-c|512|IMAGE|-c|{path}",
            // T-649: a program written onto its option, with its folder and without one
            "xterm|-T|perl|-e/usr/bin/ssh|host|tool|{path}",
            "xterm|-T|perl|-essh|host|tool|{path}",
            "foot|-T|perl|-e/usr/bin/sh|-c|{path}",
            "foot|-T|sh|-c|x|-e/usr/bin/bash|-c|{path}",
            "xterm|-essh|host|tool|{path}",
            "xterm|-e/usr/bin/ssh|host|tool|{path}",
            "xterm|-esh|-c|{path}",
            "xterm|-epython|-c|{path}",
        ];
        let missed = in_two_words(&read).filter(|w| text_fault(&words(w)).is_none());
        assert_eq!(missed.collect::<Vec<_>>(), [""; 0]);
        let fine = [
            "gimp|{path}",
            "gimp",
            "tool|--file={path}",
            "tool|file://{path}#1",
            "satty|-c|{path}",
            "sh|-c|tool \"$1\"|sh|{path}",
            "sh|script.sh|{path}",
            "python|tool.py|--file={path}",
            "powershell|-File|tool.ps1|{path}",
            "swappy|-f|{path}|-o|{path}",
            "env|A=1|GDK_BACKEND=x11|tool|{path}",
            "env|-u|HOME|tool|-S|{path}",
            "env|-S|tool --fast|{path}",
            "sh|script.sh|-cool|{path}",
            "sh|-e|script.sh|{path}",
            "bash|-o|errexit|script.sh|{path}",
            "bash|-ec|tool \"$1\"|x|{path}",
            "perl|tool.pl|-verbose|{path}",
            "perl|-e|print $ARGV[0]|{path}",
            "sed|-n|p|{path}",
            "powershell|-NoProfile|-ExecutionPolicy|Bypass|-File|tool.ps1|{path}",
            "pwsh|-NoLogo|-WindowStyle|Hidden|-file|tool.ps1|-Path|{path}",
            "flatpak|run|--file-forwarding|org.x.App|@@|{path}|@@",
            "foot|-e|tool|{path}",
            "wine|start|/ProgIDOpen|jpegfile|{path}",
            "env|--ignore-environment|A=1|tool|{path}",
            "env|-iu|HOME|--chdir=/tmp|tool|{path}",
            "env|--unset|HOME|-|A=1|tool|{path}",
            "env|sh|script.sh|{path}",
            "node|tool.js|{path}",
            "node|--print|process.argv[1]|{path}",
            "node|--no-warnings|tool.js|--file|{path}",
            "node|inspect|tool.js|{path}",
            "luajit|-joff|-O3|tool.lua|{path}",
            "php|-r|echo $argv[1];|{path}",
            "php|-f|tool.php|{path}",
            "python|-I|-c|print()|--file|{path}",
            "python3.14|-m|tool|{path}",
            "ruby|-e|puts ARGV[0]|{path}",
            "lua|-e|x=1|tool.lua|{path}",
            "awk|-f|tool.awk|{path}",
            "sed|-i.bak|s/a/b/|{path}",
            "fish|-c|tool $argv|{path}",
            "tcsh|-f|-c|tool $argv|{path}",
            "su|somebody|-c|tool \"$0\"|{path}",
            "flatpak|run|--command=sh|org.x.App|-c|tool \"$1\"|sh|{path}",
            "bash|-c|\"$X/tool\" \"$@\"|/opt/tool|{path}",
            "tool|--print|{path}",
            "tool|x:/{path}?a=1&b=2",
            "node-viewer|{path}",
            "sh.viewer|{path}",
            "timeout|--foreground|sh|script.sh|{path}",
            "systemd-run|--user|--scope|python|tool.py|{path}",
            "systemd-run|--user|sh|-c|tool \"$1\"|sh|{path}",
            "alacritty|-e|sh|script.sh|{path}",
            "uv|run|--python|python3.14|tool.py|{path}",
            "bash|/opt/tool/script|{path}",
            "podman|run|--entrypoint=sh|IMAGE|-c|tool \"$1\"|sh|{path}",
            "podman|run|-e|A=1|--entrypoint=sh|python|-c|tool \"$1\"|sh|{path}",
            "env|SHELL=/bin/sh|tool|{path}",
            "su|somebody|-c|tool \"$1\"|sh|{path}",
            "sed|-n|p|other.txt|{path}",
            "perl|-I/usr/lib/perl|tool.pl|{path}",
            "ruby|-I/opt/ruby|tool.rb|{path}",
            "xterm|-e/usr/bin/tool|{path}",
        ];
        let refused = in_two_words(&fine).filter(|yes| text_fault(&words(yes)).is_some());
        assert_eq!(refused.collect::<Vec<_>>(), [""; 0]);
    }

    /// What makes one text of its words, or runs them in too many ways, is found wherever it stands in front of the picture: no
    /// shell, interpreter or option before it takes it away unasked (auditer 7629d18e, T-647).
    #[test]
    fn no_word_in_front_hides_a_program() {
        let front = [
            "foot",
            "--title",
            "-T",
            "sh",
            "perl",
            "python",
            "sed",
            "su",
            "script",
            "node",
            "awk",
            "env",
            "-c",
            "-e",
            "-m",
            "-f",
            "-o",
            "--",
            "-",
            "x",
            "A=1",
            "a $1",
            "pwsh",
            "-File",
            "--title=sh",
            "--command=sh",
            "--entrypoint",
            "-e/usr/bin/perl",
            "-x",
        ];
        let none = std::iter::once(vec![]);
        let one = front.iter().map(|a| vec![*a]);
        let two = front
            .iter()
            .flat_map(|a| front.iter().map(|b| vec![*a, *b]));
        let fronts: Vec<Vec<&str>> = none.chain(one).chain(two).collect();
        let plain = ALL_ONE.iter().chain(&MANY_WAYS).map(|n| n.to_string());
        let onto = |n: String| [format!("-e{n}"), format!("-e/usr/bin/{n}"), n];
        for name in &plain.flat_map(onto).collect::<Vec<_>>() {
            for words in &fronts {
                for at in 0..=words.len() {
                    let (before, behind) = words.split_at(at);
                    let line = [before, &[name], behind, &["host", "tool", PATH]].concat();
                    let line: Vec<String> = line.iter().map(|w| w.to_string()).collect();
                    assert!(text_fault(&line).is_some(), "{line:?}");
                }
            }
        }
    }

    /// Whose option it is that comes right behind the name, nobody can tell: the message says where the name belongs.
    #[test]
    fn a_program_that_an_option_names_has_no_option_right_behind_it() {
        for line in in_two_words(&["podman|run|--entrypoint=sh|-c|512|IMAGE|-c|{path}"]) {
            assert_eq!(text_fault(&words(&line)), Some(LAST), "{line}");
        }
    }

    /// `env --help` of coreutils 9.8, each option that takes no word of its own, and each that does (T-643).
    #[test]
    fn no_option_of_env_hides_what_it_starts() {
        for front in [
            "-i",
            "-0",
            "-v",
            "-",
            "-iv",
            "--ignore-environment",
            "--null",
            "--debug",
            "--list-signal-handling",
            "--block-signal",
            "--default-signal",
            "--ignore-signal",
            "--block-signal=PIPE",
            "--default-signal=PIPE",
            "--ignore-signal=PIPE",
            "-u|HOME",
            "--unset|HOME",
            "--unset=HOME",
            "-uHOME",
            "-C|/",
            "--chdir|/",
            "--chdir=/",
            "-a|x",
            "--argv0|x",
            "--argv0=x",
            "--env0-from|x",
            "--env0-from=x",
            "A=1",
            "-i|A=1|B=2",
        ] {
            for shell in ["sh|-c|tool '{path}'", "sh|-c|{path}", "perl|-e|{path}"] {
                let line = format!("env|{front}|{shell}");
                assert!(text_fault(&words(&line)).is_some(), "{line}");
            }
            let line = format!("env|{front}|tool|{{path}}");
            assert_eq!(text_fault(&words(&line)), None, "{line}");
        }
    }

    /// What is in the table says the same of an option's short and its long form: the picture is never its value, and what is
    /// not in the table is refused.
    #[test]
    fn no_option_of_a_reader_gets_the_picture() {
        for r in &READERS {
            let name = r.names[0];
            let long = [r.alone_long, r.value_long, r.text_long].concat();
            let short = (b'!'..=b'~')
                .filter(|c| !b"-|".contains(c))
                .map(|c| format!("-{}", c as char));
            for option in long.into_iter().map(String::from).chain(short) {
                for line in [
                    format!("{name}|{option}|{{path}}"),
                    format!("{name}|{option}{{path}}"),
                    format!("{name}|{option}={{path}}"),
                    format!("{name}|{option}|--no-such|x|{{path}}"),
                ] {
                    let doubt = text_fault(&words(&line)).is_some();
                    // `-c --no-such`: a text that begins with a dash
                    let text = r.last.chars().any(|c| option == format!("-{c}"))
                        && line.contains("no-such");
                    assert!(doubt || text, "{line}");
                }
            }
        }
    }

    #[test]
    fn an_entry_a_shell_would_read_is_skipped() {
        let v: toml::Value =
            toml::from_str("a = ['sh', '-c', 'tool {path}']\nb = ['tool', '--file={path}']")
                .unwrap();
        let mut said = Vec::new();
        let got = super::super::parse_config(&v, "t", &mut said);
        assert_eq!(got.iter().map(|e| &*e.name).collect::<Vec<_>>(), ["b"]);
        assert!(
            said.len() == 1 && said[0].contains("a word of its own"),
            "{said:?}"
        );
    }
}
