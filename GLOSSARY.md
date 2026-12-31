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

**Batch Adoption**:
在单个 **Agent** 的指定 **Skill Scope** 中接管全部可接管 **Skill** 的操作；各技能独立判定，冲突项不改变现状。
_Avoid_: Bulk Import, Merge

**Agent Redirect**:
将指定 **Agent** 的 **Skills Root** 改到另一个位置的操作。
_Avoid_: Skill Install, Skill Update

**Supported Agent**:
内置目录或用户配置中声明的一个 **Agent** 适配定义。
_Avoid_: Running Agent, Available Program

**Agent Discovery**:
在本机证据中确认程序、配置或 **Skills Root** 存在的结果。
_Avoid_: Supported Agent

**Installed Agent**:
在 **Agent Discovery** 中同时发现可执行程序与配置或 **Skills Root** 证据的 **Agent**。
_Avoid_: Supported Agent, Configured Agent

**Cleanup Eligibility**:
一个 **Agent** 在 **Cleanup** 中是否按未安装处理；判定为找不到可执行程序，残留的配置、**Skills Root** 或项目内容均不改变结果。它不等同于 **Agent Discovery** 的状态。
_Avoid_: Using Agent Discovery status as cleanup eligibility

**Managed Link**:
由 Skillzentrale 创建并指向 **Canonical Store** 实体的技能目录链接。
_Avoid_: Any symbolic link or junction

**Cleanup**:
只协调 **Managed Link** 与技能归属关系的操作；它不改变 **Canonical Store** 中的实体，也不处理非受管技能。
_Avoid_: Purge, Adoption, Reinstall

**Update Candidate**:
受 Git 来源锁管理、本地内容与锁一致且来源中该 **Skill** 内容与锁不同的 **Skill**。
_Avoid_: Any New Commit, Modified Skill
