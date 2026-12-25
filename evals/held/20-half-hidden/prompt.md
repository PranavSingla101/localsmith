We hide the values of a project's .env file when a command prints them: env_values() reads the file, hide_values() hides the values. Secrets still got
through. With this .env

    URL=https://db.local
    FULL_URL=https://db.local/admin?token=abc
    export TOKEN="k3y-for-prod"
    # OLD=something-else

the output "https://db.local/admin?token=abc" came out as "[secret hidden]/admin?token=abc", and k3y-for-prod was not hidden at all.

Find every cause and fix them:
- No part of a value may be left showing because another value sits inside it.
- "export " before a name, spaces around the name, the "=" and the value, and one pair of matching quotes (" or ') around the value are not part of the value.
- Lines that start with # are comments. A value can hold "=" itself.
- Values under 8 characters (characters, not bytes) are still left out, counted without the quotes.
- env_values() returns each value once.

Add tests.
