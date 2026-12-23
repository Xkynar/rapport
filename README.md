<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" alt="Rapport logo">
</p>

<h1 align="center">Rapport</h1>

<p align="center">
  <b>Know who to ask, and who can introduce you.</b><br>
  A private map of the people you work with. Local, encrypted, offline.
</p>

<p align="center">
  <img src="docs/images/landscape.png" alt="The Landscape: your workplace as a map of units, people, projects and how everyone gets along">
</p>

You've been at the company for a while. You know *a lot*: who really owns the
payments stack, which consultant quietly knows Kubernetes inside out, which two
leads should never be in the same meeting. But it's all in your head.

Rapport writes it down and makes it useful. Next time you need
**"who should I talk to about X?"**, it gives you a ranked answer, tells you
why, and shows the friendliest way to get an introduction.

## Who to ask

Pick a topic, a project or a team. Rapport ranks the people who can help, from
their skills, their roles and their history, and explains every score. Below
each name is the chain of people who can introduce you.

<p align="center"><img src="docs/images/who-to-ask.gif" alt="Who to ask: ranking people for Kubernetes, then for the Checkout project"></p>

## The shortest friendly path

Want to reach someone you don't know? Rapport finds the shortest chain of
introductions from you, and it only goes through people who actually get
along. Teammates count without you recording anything, and so do former
teammates: "Ana and Rui worked together in Platform until Jan 2025".

<p align="center"><img src="docs/images/intro-path.gif" alt="Finding Rui Costa on the Landscape and showing the path from me"></p>

## The Landscape

Your workplace as a map, in two focused views:

- **Structure**: companies, departments, teams and projects as nested boxes with
  their people inside. A project wraps the teams working on it, with its
  product owner or lead inside. Consultants show up both at their own company and, as a
  ghost, in the team they work with.
- **Network**: just people and how they get along, coloured by team, with
  former colleagues dotted in. Filter to friendships or tensions, one team, or
  **Centre on me** to see them in rings: who you know directly, who is one
  intro away, and who is further out.
- **Highlight who knows…**: on Structure, pick a skill, project or team and
  the people who know it light up, with the best ones to ask listed beside
  the map.

Getting around: scroll to zoom, drag the ground to pan, drag a box or a person
to move it. Zoomed right into a box with no ground left to grab? Hold the
**middle mouse button** (or **Space**) and drag, or scroll with **two fingers**
on a trackpad, and the view moves without picking anything up. Pinch or
**⌘ + scroll** zooms.

<p align="center">
  <img src="docs/images/landscape-network.png" width="49%" alt="The Network view centred on me: people in rings by how many intros away they are, with lines for how they get along">
  <img src="docs/images/landscape-lens.png" width="49%" alt="Highlight who knows: the people who know Kubernetes light up on the Structure view">
</p>

## Everyone, at a glance

Each person has their teams and roles, projects, skills rated from *very weak*
to *expert*, how they get on with others, a dated log of your conversations,
notes and a photo. Their **History** tab is a timeline of the teams and
projects they joined and left and how their role changed, so moving someone
never loses where they were. Their **Former colleagues** are listed too, worked
out from the teams they shared and when.

<p align="center"><img src="docs/images/person.png" alt="A person's page: notes, skills and topics, units and projects"></p>

## Remember the human side

Interests and hobbies are shared tags, so you can find everyone into cycling.
Note their family (with birth years, so ages stay current), the dates worth
remembering and, in their notes, the little things they mentioned. Birthdays and dates coming
up in the next 30 days show under **Coming up** on the People page, and
Rapport gives you a heads-up when you unlock if one is today or tomorrow.

<p align="center"><img src="docs/images/personal.png" alt="A person's Personal tab: interests, family and dates"></p>

## ⌘K for everything

One shortcut, from anywhere: people, notes, teams, projects, skills, roles
and interests, with full-text search that doesn't care about accents.

<p align="center"><img src="docs/images/search.gif" alt="Searching for payments with ⌘K"></p>

## Let your AI assistant do the typing

Typing in a whole org chart is nobody's idea of fun. Turn on **Settings → AI
assistants** and Claude, ChatGPT, Copilot, Cursor or any other MCP client can
look people up, add and update them, and ask who to talk to, while Rapport is
unlocked. The assistant talks to the app directly, never to a server of ours,
but what it reads goes to its own AI service, like anything else you show it.
It's off until you turn it on. See [AI assistants](docs/assistants.md).

Prefer files? **Settings → Data** exports everything as JSON an AI can fill in,
and imports it back. Rapport shows you exactly what will be added and what
differs from what you have before it changes anything.

<p align="center"><img src="docs/images/import.png" alt="Import preview: what will be added, what conflicts, and warnings"></p>

## Yours alone

<img src="docs/images/unlock.png" align="right" width="300" alt="Unlocking the vault">

- **One encrypted file.** Everything, photos included, lives in a single
  AES-256 encrypted vault (SQLCipher), unlocked with your master password, like
  a KeePass database. Back it up like any other file.
- **No server, no account, no network.** The app can't make network
  requests at all. Nothing about your colleagues leaves your machine unless
  you export it or connect an AI assistant.
- **Locks itself** when you step away.
- **Native and fast** on macOS, Windows and Linux.

There's no password recovery: forget the master password and the data is
gone.

<br clear="right">

## Install

Download the latest build from [Releases](../../releases): a `.dmg` for macOS
(Apple Silicon and Intel), `.msi` or `.exe` for Windows, and `.deb`, `.rpm`
or `.AppImage` for Linux. No build there yet? You can
[build it from source](docs/development.md).

The builds aren't signed yet, so your OS will warn you the first time:

- **macOS**: drag Rapport to Applications and open it. If macOS says it can't
  verify the developer, go to **System Settings → Privacy & Security** and
  click **Open Anyway**. If it says the app "is damaged", run this in
  Terminal and open it again:
  ```sh
  xattr -dr com.apple.quarantine /Applications/Rapport.app
  ```
- **Windows**: on "Windows protected your PC", click **More info → Run
  anyway**.

## Learn more

- [How it works](docs/how-it-works.md): the vault, the data model, how Who to
  ask scores people, intro paths, and the JSON format.
- [AI assistants](docs/assistants.md): connecting Claude, Copilot and other
  MCP clients.
- [Developing Rapport](docs/development.md): build from source, run the tests.
- [Design](docs/DESIGN.md): the Nocturne look.

## License

[MIT](LICENSE)
