# Skillzentrale

Skillzentrale 管理本地技能及其在不同 Agent 中的可用性。

## Language

**Skill**:
一个具有名称、可供 **Agent** 使用的指令单元，包含其必需的辅助资源。
_Avoid_: Plugin, Prompt

**Agent**:
能够使用一个或多个 **Skill** 的本地应用程序。
_Avoid_: Model, Preset

**Skills Root**:
作为一个 **Agent** 的技能来源呈现的目录。
_Avoid_: Library

**Canonical Store**:
保存用户级 **Skill** 唯一权威实体的 **Skills Root**。
_Avoid_: Agent-specific Copy

**Skill Scope**:
一个 **Skill** 的可见边界，分为用户级和项目级。
_Avoid_: Installation Location

**Adoption**:
将已有 **Skill** 纳入 **Canonical Store** 及其受管链接的过程。
_Avoid_: Merge, Copy-only Install

**Agent Redirect**:
将指定 **Agent** 的 **Skills Root** 改到另一个位置的操作。
_Avoid_: Skill Install, Skill Update

**Supported Agent**:
内置目录或用户配置中声明的一个 **Agent** 适配定义。
_Avoid_: Running Agent, Available Program

**Agent Discovery**:
在本机证据中确认程序、配置或 **Skills Root** 存在的结果。
_Avoid_: Supported Agent

**Update Candidate**:
受 Git 来源锁管理、本地内容与锁一致且来源中该 **Skill** 内容与锁不同的 **Skill**。
_Avoid_: Any New Commit, Modified Skill
