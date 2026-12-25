#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub id: u32,
    pub title: String,
}

#[derive(Default)]
pub struct Db {
    pub chats: Vec<Chat>,
    pub log: Vec<String>,
}

impl Db {
    pub fn add(&mut self, title: &str) -> u32 {
        let id = self.chats.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        self.chats.push(Chat { id, title: title.into() });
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

    /// Newest first: "3:Fix the cart, 1:Hello".
    pub fn list(&self) -> String {
        let all: Vec<String> = self.chats.iter().rev().map(|c| format!("{}:{}", c.id, c.title)).collect();
        all.join(", ")
    }
}
