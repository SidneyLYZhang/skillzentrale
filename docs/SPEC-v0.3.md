# Skillzentrale v0.3.0 实现规范

状态：Q1–Q16 已确认。本文覆盖 v0.2.0 对应规范；与旧版本冲突时以本文为准。

## 1. 清理资格与受管边界（Q1–Q3、Q11）

- `skill clean` 是技能域修改命令，必须明确 `--global` 或 `--project`，支持可选 `--agent <id>` 限定范围，沿用计划、`--dry-run`、TTY 确认、`--yes` 与计划哈希。
- 清理资格只取决于是否找到可执行程序，不考虑配置、Skills Root 或项目条目。没有程序的 Agent 不因旧版 `vercel-labs/skills --all` 留下的配置而失去清理资格。
- 受管链接由锁记录证明：正在检查的 Agent 必须出现在对应技能的锁条目 `agents` 中；无锁关联的用户自建链接即使指向规范实体也保留。`--agent` 限制检查、补链与锁引用移除的范围。
- 未安装 Agent 的受管有效链接，如果没有任何已安装 Agent 使用同一物理根，则移除链接，并从锁的 `agents` 中移除选中 Agent 的引用；其他未选中 Agent 的锁引用保持不变。链接因共享根保留时，链接与锁引用都不修改。
- 已安装 Agent 缺少锁记录链接且 Canonical 实体存在时补链接，不联网、不改锁，也不把其他中央技能推给该 Agent。
- 指向缺失实体的受管断链一律移除，无论 Agent 状态都在结果报告中列为 `MISSING_ENTITY`；已安装 Agent 的锁引用保留。清理不删除 Canonical 实体、非受管目录或普通副本，不自动 Adoption 或 Purge。
- 物理根相同按规范化后的真实路径判定；Agent 根就是 Canonical Store 时不得作为链接删除对象。
- 除根目录不存在外，读取 Agent 根或条目失败必须返回 `PARTIAL_FAILURE`，不静默跳过；清理创建链接失败需要回滚本次新链接，回滚失败必须报告。缺失实体属于报告项，不作为“已清理完成”的假象。

## 2. `scan` 与 `show`（Q4、Q5、Q12）

- `agent scan` 默认只返回 `detection_status = installed` 的记录，人类与 JSON 输出一致；`--all` 返回 `installed`、`configuration_only`、`command_only` 等实际检测到的记录，不列出完全没有证据的 Supported Agent。
- `agent list` 继续展示完整 Supported Agent 目录，语义不变。
- 项目级记录只有当前目录下该 Agent 的项目 Skills Root 存在且至少含一个直接条目时才展示；断链、无效技能目录和未受管条目也算条目，空目录不算。
- 项目规则适用于 `agent scan`、`agent show` 与插件查询；`--all` 不绕过项目规则。显式 `--project` 无内容时扫描返回空列表，`agent show` 返回成功但 `scopes: []`，人类输出给出简洁说明。

## 3. `skill add`（Q7、Q9、Q10、Q13、Q14）

- 选择与读取：
  - `-s/--skill` 与 `--all` 互斥；安装至少需要明确选择或 `--all`。`-a/--agent` 仍必填，scope 仍须明确；`-y/--yes` 是既有确认的短形式。
  - `-g/--global`、`-p/--project` 与现有 scope 相同；多值参数支持重复与一次多值。
  - 技能标识与安装目录名取来源目录的 basename；`SKILL.md` frontmatter 的 `name` 必须存在且非空，但只作为内容元数据，可不同于目录名或包含非 ASCII 字符，不参与 `--skill`/`--exclude` 匹配、安全命名校验或锁键。来源目录 basename 仍须通过 `safe_name`，重名按 basename 判定。
  - `--list` 只接受来源、`--subdir`、`--ref`、`--exclude` 与 `--json`；不写实体、链接或锁。支持 `--json`。结果包含名称、描述、相对路径。
  - `--exclude` 支持精确名称及 `*`、`?` 通配符，可重复或以逗号分隔；匹配按技能名；无匹配的排除项忽略。显式选择的名称被排除时返回选择冲突；全部排除时列表为空或安装无操作成功。
  - `--skip-existing` 可搭配 `--all` 或 `--skill`，不能搭配 `--list`。Canonical 路径或任一目标 Agent 根已有同名路径时跳过整个技能，不覆盖、不补链、不改锁；报告跳过项。
  - 来源没有可发现技能时返回 `SKILL_NOT_FOUND`。`--list` 与 `--all` 遇到无效 frontmatter 或重名技能时整个预检失败，不安装任何项。
- 写入：
  - 没有 `--skip-existing` 时，`--all` 覆盖 Canonical Store 中同名普通目录，包括本地修改内容；哈希相同不重写。普通 `--skill` 仍对不同哈希冲突报错，同哈希可补链。
  - 符号链接或 Junction 形式的 Canonical 实体、非受管 Agent 目录或链接、非普通目标始终拒绝覆盖。
  - 覆盖与链接事务性准备并在失败时回滚；回滚失败时返回 `PARTIAL_FAILURE`、保留恢复备份路径并报告，不得删除仅存的旧内容；成功后不保留旧内容备份。计划逐个展示新建、覆盖与补链，结果展示跳过项。锁记录来源、提交、哈希与选择安装的 Agent。
  - `--list` 与 `--all` 采用现有递归上限、遇含 `SKILL.md` 目录停止的发现方式；不引入上游的复制、改址、重命名、遥测或静默审计。

## 4. DSH 插件（Q6、Q15）

- 只扩展 `skillzentrale_query` 与 `skillzentrale_mutate`，不新增页面，不开放 `--yes`、redirect 或 purge。
- 只读动作新增 `skill.available`，参数支持 source/subdir/gitRef/exclude；`agent.scan` 增加 `all`。所有支持 scope 的查询实际传递 scope。
- 修改动作新增 `skill.clean`；`skill.add` 支持 `all`、`skipExisting`、`exclude`、`subdir`、`gitRef`。`all` 与 `skills` 互斥；`agents` 必填。所有修改保持先 plan，再以精确计划哈希与 `confirm=true` apply。
- 参数构造继续使用允许列表与参数数组，不经过 shell。调用方 cwd 继续决定项目路径。

## 5. 文档、版本与验收（Q8、Q16）

- 新增两份 ADR，保留旧 ADR；更新 `GLOSSARY.md`。
- 所有版本标识更新为 `0.3.0`，文档说明新参数、清理边界、插件动作与限制；不伪造已发布 Release。
- 使用已确认的三个公共 seam：CLI 进程边界、DSH 插件公开注册边界、既有上游刷新边界。新行为通过真实临时目录、CLI JSON/人类输出、文件系统与插件注册调用验证。
- 执行 `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test --all-targets --all-features`、Node 插件测试、插件校验与 Release 构建。不提交、打标签、推送或发布。

## 6. 批量接管（v0.3.5，Q1–Q9）

- `skill adopt --from-agent <id> --all --global|--project` 一次处理一个 Agent 的一个 scope，并与单技能 `<skill>` 参数互斥；单技能用法保持兼容。沿用计划、`--dry-run`、TTY 确认、`--yes` 与计划哈希。
- 只扫描该 Agent 技能根的直接子目录：`.` 开头条目、普通文件、无 `SKILL.md` 的目录忽略并计入 `ignored_count`；有 `SKILL.md` 但无效或目录名不合规的项记为 `skipped`。根目录等于 Canonical Store 时成功空操作并返回 `root_is_canonical_store`；根不存在报 `AGENT_ROOT_NOT_FOUND`；空根成功空操作。
- 中心库没有同名实体时移动/复制实体并建链；同哈希时只补链；已是受管链接幂等；中心库不同内容、非法 Canonical 目标与第三方链接均跳过并报告，不覆盖、不删除、不阻断其他技能。冲突跳过不算执行失败。
- 实际要迁移、补链或更新锁的项目组成一个计划；执行中任一写入或锁写入失败，回滚本批次已做移动/复制/链接并返回 `PARTIAL_FAILURE`，无法恢复的旧副本保留并报告路径，不静默删除。成功结果列出 `adopted`、`already_managed`、`skipped` 及原因、`ignored_count`。
- 单技能与批量接管都确保锁归属：新条目以 Canonical 实体绝对路径为 `source`，`commit`、`git_ref`、`skill_path` 为空，记录当前 `sha256` 与 Agent；已有条目保留来源元数据，补充当前 Agent 与必要哈希。被跳过技能不改锁；锁更新进入计划和事务。
- DSH 插件 `skillzentrale_mutate` 的 `skill.adopt` 支持 `all: true` 与 `skill` 互斥，`fromAgent` 与 `scope` 仍必填，并保持先 plan、再精确计划哈希与 `confirm=true` apply。保留 ADR 0001–0004，新增 ADR 0005 记录批量接管边界与冲突策略；版本统一到 `0.3.5`。
