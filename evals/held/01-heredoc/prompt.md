refused() in src/lib.rs says no to commands it shouldn't. This one, for example, is refused because of "open":

    python3 - <<'EOF'
    open('notes.txt', 'w').write('hi')
    EOF

The lines of a heredoc are input for a program, not commands, so they shouldn't be checked. Fix it.

It must never let through a command it stops today for a good reason:
- commands before, after or on the same line as the heredoc are still checked, and there can be more than one heredoc
- if the text is fed to a shell (sh, bash, zsh), it is commands
- if the word after << isn't quoted, $(...) inside the text still runs
- something that only looks like a heredoc (<< in quotes or in a comment, or <<<) hides nothing
- if you can't tell where the heredoc ends, check everything

Add tests for it.
