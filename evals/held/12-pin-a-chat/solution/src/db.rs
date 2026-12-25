#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub id: u32,
    pub title: String,
    pub pinned: bool,
}

#[derive(Default)]
pub struct Db {
    pub chats: Vec<Chat>,
    pub log: Vec<String>,
}

impl Db {
    pub fn add(&mut self, title: &str) -> u32 {
        let id = self.chats.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        self.chats.push(Chat { id, title: title.into(), pinned: false });
        id
    }

    fn find(&mut self, id: u32) -> Result<&mut Chat, &'static str> {
        self.chats.iter_mut().find(|c| c.id == id).ok_or("no_chat")
    }

    pub fn delete(&mut self, id: u32) -> Result<(), &'static str> {
        self.find(id)?;
        self.chats.retain(|c| c.id != id);
        self.log.push(format!("chat.delete {id}"));
        Ok(())
    }

    pub fn rename(&mut self, id: u32, title: &str) -> Result<(), &'static str> {
        self.find(id)?.title = title.into();
        self.log.push(format!("chat.rename {id}"));
        Ok(())
    }

    /// Pins or unpins a chat. One that's already so stays so, and isn't logged.
    pub fn pin(&mut self, id: u32, on: bool) -> Result<(), &'static str> {
        let chat = self.find(id)?;
        if chat.pinned != on {
            chat.pinned = on;
            self.log.push(format!("chat.pin {id}"));
        }
        Ok(())
    }

    /// Pinned first, then newest first: "3*:Fix the cart, 1:Hello".
    pub fn list(&self) -> String {
        let (pinned, rest): (Vec<&Chat>, Vec<&Chat>) = self.chats.iter().rev().partition(|c| c.pinned);
        let mark = |c: &Chat| if c.pinned { "*" } else { "" };
        let all: Vec<String> =
            pinned.iter().chain(&rest).map(|c| format!("{}{}:{}", c.id, mark(c), c.title)).collect();
        all.join(", ")
    }
}
