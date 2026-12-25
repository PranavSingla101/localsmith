lines.py should list every line of Rust that opens a connection. It misses this one:

    let s = ("http://a", TcpStream::connect(a));

code_only() cuts the line at the first //, even when that's inside a string. Fix it: only a real // comment is cut off. Mind escaped quotes in
strings ("a\"b") and quote characters on their own ('"' and '\''), and that ' also starts a lifetime (&'a str). Strings over several lines, raw strings and /* */
comments don't need to work. Add tests.
