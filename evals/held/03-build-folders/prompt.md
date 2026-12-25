fold() in src/lib.rs lists changed files, and counts the ones in build folders instead of naming them. It treats every folder
called "target" as Cargo's build folder. Some projects have a source folder with that name, and its changes get hidden.

Cargo puts a file called CACHEDIR.TAG straight inside the target folder it makes. Only treat a folder called "target" as a build
folder when it has that file. The other names on the list stay as they are.

To know this, fold() needs the project's file list. Change it to

    pub fn fold(changed: &[String], files: &[String]) -> Vec<String>

where files holds the path of every file in the project now. A project can have several target folders, and only some may be
Cargo's. Update the tests and add new ones.
