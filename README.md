# TeamSpace

**Project-first Collaboration for Student Teams**

> **Stop chasing messages. Start completing projects.**
>
> Đừng để công việc nhóm bị mắc kẹt trong những cuộc trò chuyện. Hãy cùng nhau hoàn thành dự án.

TeamSpace là ứng dụng cộng tác dành cho các nhóm học tập, giúp đưa toàn bộ vòng đời của một dự án — từ phân công nhiệm vụ, thảo luận, nộp sản phẩm đến đánh giá và hoàn thành — vào một không gian thống nhất.

Ứng dụng hiện tại là một **desktop client** viết bằng Rust + Dioxus, kết nối tới **Axum API** và **PostgreSQL**. Định hướng dài hạn là mở rộng thêm mobile và các tính năng cộng tác nâng cao.

> **Trạng thái:** MVP đang trong quá trình phát triển. Backend cho workflow cốt lõi (Auth → Projects → Members → Tasks → Discussion) đã chạy được và có integration test. Giao diện desktop đã bao phủ các màn hình chính. Các module Deliverables, Review, Notifications, Dashboard nâng cao và Settings vẫn đang nằm trong roadmap.

---

## Mục lục

1. [Giới thiệu](#gioi-thieu)
2. [Vấn đề & giải pháp](#van-de)
3. [Đối tượng người dùng](#doi-tuong)
4. [Workflow cốt lõi](#workflow)
5. [Tính năng hiện có](#tinh-nang-hien-tai)
6. [Roadmap & tính năng tương lai](#roadmap)
7. [Kiến trúc hệ thống](#kien-truc)
8. [Cấu trúc repository](#cau-truc)
9. [Công nghệ sử dụng](#cong-nghe)
10. [Yêu cầu hệ thống](#yeu-cau)
11. [Cài đặt từ A đến Z](#cai-dat)
12. [Hướng dẫn sử dụng](#su-dung)
13. [API Reference](#api)
14. [Mô hình dữ liệu](#du-lieu)
15. [Mô hình bảo mật](#bao-mat)
16. [Kiểm thử & validation](#kiem-thu)
17. [Troubleshooting](#khac-phuc)
18. [Giới hạn hiện tại](#gioi-han)
19. [Đóng góp](#dong-gop)
20. [Giấy phép](#license)
21. [Tài liệu tham khảo](#tai-lieu)

---

<a id="gioi-thieu"></a>
## 1. Giới thiệu

Khi làm bài tập nhóm, sinh viên thường phải ghép nhiều công cụ với nhau:

- Messenger hoặc Zalo để trao đổi.
- Google Drive để lưu tài liệu.
- Google Docs để soạn nội dung.
- Canva để thiết kế slide.
- Trello/Notion để quản lý task.
- Email để nhắc deadline.

Thông tin bị phân tán, deadline dễ bị bỏ sót, feedback bị trôi, và không ai biết chắc phiên bản nào là sản phẩm cuối cùng.

TeamSpace giải quyết vấn đề đó bằng cách đặt **dự án** làm trung tâm. Mỗi dự án có thành viên, nhiệm vụ, thảo luận và — trong các phiên bản tiếp theo — sản phẩm bàn giao cùng quy trình review.

### Điểm khác biệt

- **Project-first:** dự án là trung tâm, không phải một khung chat chung.
- **Workflow hoàn chỉnh:** hướng tới chuỗi `Project → Tasks → Discussion → Deliverables → Review → Completion`.
- **Deliverable-oriented:** theo dõi kết quả thực tế, không chỉ trạng thái task.
- **Rust-first:** client Dioxus, backend Axum/Tokio, database PostgreSQL/SQLx.
- **Student-first:** đơn giản, dễ dùng, phù hợp nhóm 3–10 người.

---

<a id="van-de"></a>
## 2. Vấn đề & giải pháp

### Vấn đề

| Vấn đề | Hệ quả |
|---|---|
| Công việc giao qua tin nhắn | Không ai theo dõi được tiến độ tổng thể |
| Deadline không rõ ràng | Thành viên quên việc, nộp muộn |
| Tài liệu nằm rải rác | Khó tìm, khó biết bản nào là bản cuối |
| Feedback trong chat | Bị trôi, không gắn với task hay sản phẩm |
| Không có trạng thái review | Không biết sản phẩm đã được duyệt hay chưa |
| Leader quá tải | Phải hỏi tiến độ thủ công từng người |

### Giải pháp

TeamSpace tổ chức công việc theo cấu trúc:

```text
Project
├── Members        # ai tham gia
├── Tasks          # việc cần làm, ai làm, đang ở đâu
├── Discussion     # trao đổi gắn với dự án
├── Deliverables   # sản phẩm/link/file được nộp (roadmap)
└── Review         # feedback, yêu cầu sửa, phê duyệt (roadmap)
```

Mỗi hành động đều được kiểm tra quyền ở backend. Client chỉ hiển thị hoặc ẩn nút để thuận tiện; quyết định cuối cùng luôn nằm ở server.

---

<a id="doi-tuong"></a>
## 3. Đối tượng người dùng

### Người dùng chính

- Nhóm 3–10 sinh viên làm bài tập nhóm.
- Nhóm thuyết trình, nhóm nghiên cứu.
- Nhóm tổ chức sự kiện trong trường.
- Câu lạc bộ học thuật, nhóm làm dự án sáng tạo.

### Vai trò

| Vai trò | Quyền chính |
|---|---|
| **Project Owner** | Tạo/sửa/xóa dự án, quản lý thành viên, xóa task, tham gia mọi hoạt động |
| **Project Member** | Xem dự án, tạo/sửa task, thảo luận, nhận task |
| **Reviewer** (roadmap) | Xem sản phẩm, feedback, yêu cầu chỉnh sửa, phê duyệt |

Một người có thể giữ nhiều vai trò. Trong phiên bản hiện tại, vai trò được suy ra từ `projects.owner_id` và bảng `project_members`, không lưu trùng lặp vai trò owner.

---

<a id="workflow"></a>
## 4. Workflow cốt lõi

### Luồng tổng quát

```text
1. Đăng ký / đăng nhập
2. Tạo dự án
3. Thêm thành viên (bằng email đã đăng ký)
4. Tạo task, giao người phụ trách
5. Thành viên cập nhật trạng thái task
6. Trao đổi trong Discussion của dự án
7. Nộp sản phẩm bàn giao            (roadmap)
8. Reviewer feedback / yêu cầu sửa   (roadmap)
9. Phê duyệt và hoàn thành dự án     (roadmap)
```

### Trạng thái task hiện tại

```text
todo → in_progress → done
```

Các trạng thái mở rộng theo PRD sẽ được bổ sung sau:

```text
todo → in_progress → submitted → in_review → approved
                         ↑            │
                         └── revision_requested
```

### Ví dụ thực tế

1. Leader tạo dự án **“Biến đổi khí hậu”**.
2. Leader thêm 5 thành viên bằng email.
3. Leader tạo các task: *Nghiên cứu*, *Viết nội dung*, *Thiết kế slide*.
4. Mỗi task được giao cho một thành viên và có trạng thái ban đầu `todo`.
5. Thành viên chuyển task sang `in_progress`, rồi `done`.
6. Cả nhóm trao đổi trong Discussion Hub của dự án.
7. Trong phiên bản tiếp theo, người thiết kế gửi link Canva, leader review và phê duyệt.

---

<a id="tinh-nang-hien-tai"></a>
## 5. Tính năng hiện có

### 5.1 Bảng trạng thái

| Tính năng | Backend | Desktop UI | Ghi chú |
|---|---|---|---|
| Đăng ký / đăng nhập / đăng xuất | ✅ | ✅ | Email + password |
| Xem thông tin tài khoản hiện tại | ✅ | ✅ | `GET /auth/me` |
| Quản lý session | ✅ | ✅ | Token opaque, hết hạn sau 7 ngày |
| Tạo / sửa / xóa dự án | ✅ | ✅ | Chỉ owner được sửa/xóa |
| Danh sách dự án của tôi | ✅ | ✅ | Gồm dự án sở hữu và được tham gia |
| Thêm / xóa thành viên | ✅ | ✅ | Thêm bằng email đã đăng ký |
| Tạo / sửa / xóa task | ✅ | ✅ | Member được tạo/sửa; chỉ owner được xóa |
| Giao task cho thành viên | ✅ | ✅ | Assignee phải là participant |
| Trạng thái task | ✅ | ✅ | `todo`, `in_progress`, `done` |
| Lọc task theo trạng thái | — | ✅ | Lọc phía client |
| Thảo luận theo dự án | ✅ | ✅ | Tin nhắn mới nhất trước, phân trang cursor |
| Trả lời tin nhắn (reply) | ✅ | 🚧 | API và component đã có; màn hình đang được nối hoàn chỉnh |
| Cảm xúc tin nhắn (reaction) | ✅ | 🚧 | 5 emoji cố định; API và component đã có |
| Tải tin nhắn cũ hơn | ✅ | ✅ | Cuộn lên hoặc bấm “Load earlier” |
| Deliverables | ❌ | ❌ | Roadmap Phase 3 |
| Review workflow | ❌ | ❌ | Roadmap Phase 3 |
| Notifications | ❌ | ❌ | Roadmap Phase 4 |
| Dashboard tiến độ | ❌ | ❌ | Roadmap Phase 4 |
| Settings / localization | ❌ | ❌ | Roadmap Phase 4 |
| Kanban board | ❌ | ❌ | Roadmap Phase 5 |

### 5.2 Authentication

- Đăng ký bằng `email`, `password`, `display_name`.
- Email được trim và lowercase trước khi lưu; unique index trên `lower(email)` đảm bảo không trùng kiểu `Alice@…` và `alice@…`.
- Mật khẩu được hash bằng **Argon2id** với salt ngẫu nhiên cho từng lần hash.
- Đăng nhập trả về token opaque 256-bit; server chỉ lưu **SHA-256 hash** của token.
- Session hết hạn sau **7 ngày**.
- Đăng xuất xóa session phía server.
- Lỗi “sai email” và “sai mật khẩu” trả về cùng một thông báo để tránh lộ tài khoản.
- Server dùng dummy hash khi email không tồn tại để giảm lệch thời gian phản hồi.

### 5.3 Projects

- Tạo dự án với `name` (bắt buộc, tối đa 120 ký tự) và `description` (tùy chọn, tối đa 2000 ký tự).
- Danh sách dự án trả về các dự án người dùng sở hữu hoặc là thành viên.
- Owner được sửa `name`, `description`; có thể xóa dự án.
- Xóa dự án sẽ xóa cascade members, tasks, discussion messages và reactions.
- Người không có quyền nhận `404` thay vì `403` để không lộ sự tồn tại của dự án.
- Member cố sửa/xóa dự án nhận `403` vì họ đã biết dự án tồn tại.

### 5.4 Members

- Owner thêm thành viên bằng email của một tài khoản **đã đăng ký**.
- Chưa có luồng gửi lời mời qua email; đây là chủ ý trong milestone hiện tại.
- Owner không thể bị thêm làm member và không thể bị xóa khỏi dự án.
- Xóa member sẽ tự động bỏ gán các task mà người đó đang phụ trách, nhưng **không xóa task**.
- Danh sách member luôn có owner đầu tiên với role `owner`, sau đó là các member theo thứ tự tham gia.

### 5.5 Tasks

- Tạo task với `title` (bắt buộc, tối đa 200 ký tự), `description` (tùy chọn, tối đa 2000 ký tự) và `assignee_id` (tùy chọn).
- Assignee phải là owner hoặc member của dự án.
- Member được tạo và cập nhật task.
- Chỉ owner được xóa task.
- Task list trả về mới nhất trước.
- UI hỗ trợ lọc theo trạng thái và đổi trạng thái nhanh bằng dropdown.
- `PATCH` phân biệt rõ:
  - Bỏ trường → giữ nguyên.
  - `description: null` → xóa mô tả.
  - `assignee_id: null` → bỏ gán.

### 5.6 Discussion

- Mỗi dự án có một conversation riêng.
- Tin nhắn tối đa 2000 ký tự.
- API trả về tối đa 50 tin nhắn mỗi trang, theo thứ tự thời gian tăng dần trong trang.
- Phân trang bằng cursor opaque; client tải thêm tin cũ khi cuộn lên.
- Reply được giới hạn trong cùng một dự án bằng composite foreign key.
- Reaction hỗ trợ 5 emoji: `👍`, `❤️`, `😂`, `🎉`, `👀`.
- Thêm/xóa reaction là idempotent.
- UI hiện tại đã hỗ trợ gửi tin nhắn, tải tin cũ và hiển thị timeline. Phần reply/reaction đang được hoàn thiện ở màn hình Discussion.

### 5.7 Giao diện desktop

| Màn hình | Nội dung |
|---|---|
| **Login** | Email, password, chuyển sang đăng ký |
| **Register** | Tên, email, password; tự đăng nhập sau khi tạo tài khoản |
| **Dashboard** | Danh sách dự án, tạo dự án mới, trạng thái loading/empty/error |
| **Project Detail** | Thông tin dự án, members, tasks, lối vào discussion, sửa/xóa dự án |
| **Discussion Hub** | Sidebar danh sách dự án, chat pane, tải tin cũ, composer |
| **App Shell** | Sidebar Projects/Discussion, thông tin người dùng, đăng xuất |

Giao diện dùng tông giấy ấm, sidebar ink đậm và một accent xanh calm. CSS được nhúng trực tiếp vào binary qua `include_str!`.

---

<a id="roadmap"></a>
## 6. Roadmap & tính năng tương lai

Roadmap bám theo `MVP Product Requirements Document.md` và `Product Strategy v2.md`.

### P0 — Hoàn thiện workflow cốt lõi

- [x] Authentication email/password.
- [x] Projects CRUD.
- [x] Project membership.
- [x] Tasks CRUD + assignee + status.
- [x] Project discussion + phân trang.
- [ ] Hoàn thiện UI reply/reaction.
- [ ] Task discussion theo từng task.
- [ ] Deadline, priority, checklist cho task.
- [ ] Sáu trạng thái task đầy đủ: `todo`, `in_progress`, `submitted`, `in_review`, `approved`, `revision_requested`.
- [ ] Deliverables: gửi link, upload file, metadata, danh sách sản phẩm.
- [ ] Review workflow: feedback, yêu cầu chỉnh sửa, phê duyệt, lịch sử review.
- [ ] Project Overview có tiến độ tổng quan.
- [ ] Home Dashboard: task của tôi, deadline sắp tới, task quá hạn, hoạt động gần đây.
- [ ] Notifications: được thêm vào dự án, được giao task, có bình luận, có feedback, được duyệt.

### P1 — Cải thiện trải nghiệm sau MVP

- [ ] Kanban board theo trạng thái.
- [ ] Activity timeline của dự án.
- [ ] Tìm kiếm trong dự án.
- [ ] Direct message và group message.
- [ ] Project templates: School Presentation, Group Assignment, Research Project, Event Planning, Design Project.
- [ ] Quản lý tài liệu và ghi chú dùng chung.
- [ ] Phiên bản sản phẩm bàn giao.
- [ ] Settings: theme Light/Dark/System, ngôn ngữ Việt/Anh, notification preferences.
- [ ] Quản lý session nâng cao (xem/xóa các session khác).

### P2 — Mở rộng dài hạn

- [ ] Google OAuth; cân nhắc Facebook OAuth.
- [ ] Realtime presence và cập nhật realtime.
- [ ] Phân tích hiệu suất dự án.
- [ ] Workflow tùy chỉnh.
- [ ] Tích hợp sâu Google Drive/Canva.
- [ ] Tự động hóa công việc.
- [ ] AI hỗ trợ tóm tắt và quản lý dự án.
- [ ] Mobile client.
- [ ] Object storage cho file deliverables.

### Không nằm trong phạm vi gần

- Video call / voice call.
- Slack-like messaging đầy đủ.
- Trình soạn thảo tài liệu/slide.
- Calendar độc lập.
- Analytics nâng cao.
- Microservices.
- Enterprise billing.

---

<a id="kien-truc"></a>
## 7. Kiến trúc hệ thống

TeamSpace là một **modular monolith**:

```text
┌─────────────────────────────────────────────┐
│              Dioxus Desktop Client          │
│                 apps/client                 │
│  pages / components / api / state / routes  │
└──────────────────────┬──────────────────────┘
                       │ HTTP JSON
                       │ Authorization: Bearer <token>
                       ▼
┌─────────────────────────────────────────────┐
│                 Axum API                    │
│                 apps/server                 │
│  auth │ projects │ members │ tasks │        │
│  discussion │ sessions │ users │ errors     │
└──────────────────────┬──────────────────────┘
                       │ SQLx (runtime queries)
                       ▼
┌─────────────────────────────────────────────┐
│                PostgreSQL                   │
│                migrations/                  │
│  users, sessions, projects, project_members │
│  tasks, discussion_messages, reactions      │
└─────────────────────────────────────────────┘

            crates/domain
      normalize_email, domain rules
```

### Nguyên tắc thiết kế

- **Modular monolith:** một server, nhiều module theo domain; không microservices.
- **Ranh giới rõ ràng:** handler → module domain tương ứng → SQLx → PostgreSQL.
- **Không dùng SQLx compile-time macros:** dự án dùng `sqlx::query` / `query_as` runtime để không phụ thuộc metadata database lúc build.
- **Authorization là một phần của từng thao tác**, không phải bước kiểm tra rời rạc.
- **Ownership có một nguồn sự thật duy nhất:** `projects.owner_id`; owner không được lưu trong `project_members`.
- **Lỗi an toàn:** message trả về client là chuỗi tĩnh; log database chỉ ghi SQLSTATE, không ghi SQL/parameter/secret.
- **Migrations incremental:** mỗi thay đổi schema có đủ `.up.sql` và `.down.sql`.

### Luồng request điển hình

```text
Client
  → gửi request kèm Bearer token
  → AuthUser extractor hash token và tìm session còn hạn
  → handler kiểm tra quyền truy cập project
  → validate input
  → gọi SQLx query
  → trả JSON response hoặc error response thống nhất
```

---

<a id="cau-truc"></a>
## 8. Cấu trúc repository

```text
TeamSpace/
├── apps/
│   ├── client/                 # Dioxus desktop app
│   │   ├── assets/main.css     # design tokens + component styles
│   │   └── src/
│   │       ├── main.rs         # entrypoint
│   │       ├── app.rs          # app root, session + route state
│   │       ├── api.rs          # typed HTTP client
│   │       ├── state.rs        # AppState, Session
│   │       ├── routes.rs       # in-memory routes
│   │       ├── format.rs       # date/time formatting
│   │       ├── components/     # reusable UI primitives
│   │       └── pages/          # Login, Register, Dashboard, Project, Discussion
│   └── server/                 # Axum API
│       ├── src/
│       │   ├── main.rs         # startup, DB pool, migrations, listener
│       │   ├── lib.rs          # router + module wiring
│       │   ├── auth.rs         # register/login/logout/me + AuthUser
│       │   ├── sessions.rs     # opaque sessions
│       │   ├── users.rs        # user persistence
│       │   ├── password.rs     # Argon2id
│       │   ├── projects.rs     # project CRUD + access rules
│       │   ├── members.rs      # membership
│       │   ├── tasks.rs        # task CRUD
│       │   ├── discussion.rs   # messages, replies, reactions
│       │   └── errors.rs       # unified error responses
│       └── tests/              # integration tests + shared harness
├── crates/
│   ├── domain/                 # domain rules, email normalization
│   └── common/                 # shared utilities (placeholder)
├── migrations/                 # SQLx migrations (up/down)
├── docs/                       # reserved for architecture/API/database docs
├── Cargo.toml                  # workspace
├── Cargo.lock
├── .env                        # local secrets, gitignored
└── README.md
```

### Ghi chú

- `crates/common` hiện chỉ là placeholder; chưa có logic dùng chung đáng kể.
- `docs/` đang trống; tài liệu sản phẩm hiện nằm ở root.
- Client không dùng URL router; điều hướng được giữ trong bộ nhớ vì desktop app không có address bar. Khi cần, có thể thay bằng Dioxus Router.

---

<a id="cong-nghe"></a>
## 9. Công nghệ sử dụng

| Thành phần | Công nghệ | Vai trò |
|---|---|---|
| Ngôn ngữ | Rust (edition 2024) | Toàn bộ client + server |
| Workspace | Cargo workspace | Quản lý 4 crate |
| Frontend | Dioxus 0.7 (desktop) | Giao diện desktop |
| HTTP client | reqwest 0.12 | Gọi API từ client |
| Backend | Axum 0.8 + Tokio 1.x | HTTP API async |
| Database | PostgreSQL | Lưu trữ dữ liệu |
| Database access | SQLx 0.9 | Query async, migrations |
| Password hashing | Argon2 0.6 (Argon2id) | Bảo vệ mật khẩu |
| Session token | getrandom + SHA-256 + hex | Token opaque 256-bit |
| Serialization | serde / serde_json | JSON request/response |
| Time | chrono | Timestamp UTC |
| Testing | Rust test + tower `oneshot` | Unit + integration test in-process |

---

<a id="yeu-cau"></a>
## 10. Yêu cầu hệ thống

### Bắt buộc

- **Rust stable** có hỗ trợ edition 2024 (khuyến nghị bản mới nhất).
- **Cargo** đi kèm Rust.
- **PostgreSQL 12+** (khuyến nghị bản mới).
- **Windows 10/11**, macOS hoặc Linux cho server.
- Với desktop client trên Windows: **WebView2 Runtime** (thường có sẵn trên Windows 11).

### Khuyến nghị

- Git.
- Một PostgreSQL GUI (pgAdmin, DBeaver, TablePlus) nếu muốn xem dữ liệu.
- PowerShell hoặc terminal tương đương.

### Kiểm tra nhanh

```bat
rustc --version
cargo --version
psql --version
```

---

<a id="cai-dat"></a>
## 11. Cài đặt từ A đến Z

### 11.1 Clone repository

```bat
git clone <REPOSITORY_URL> TeamSpace
cd /d TeamSpace
```

### 11.2 Chuẩn bị PostgreSQL

#### Khởi động PostgreSQL trên Windows

Nếu PostgreSQL được cài tại `D:\Tool\pgsql`:

```bat
cd /d D:\Tool\pgsql\bin
pg_ctl -D D:\Tool\pgsql\data -l logfile start
```

Kiểm tra:

```bat
pg_isready -h 127.0.0.1 -p 5432
```

Nếu PostgreSQL đã chạy, **không khởi động thêm instance**.

#### Tạo database

```bat
createdb -U postgres teamspace
```

Hoặc dùng `psql`:

```bat
psql -U postgres -c "CREATE DATABASE teamspace;"
```

Nếu database đã tồn tại, bỏ qua bước này.

### 11.3 Tạo file `.env`

Tạo file `.env` ở thư mục gốc repository:

```env
DATABASE_URL=postgres://postgres:YOUR_PASSWORD@127.0.0.1:5432/teamspace
```

Lưu ý:

- Thay `YOUR_PASSWORD` bằng mật khẩu PostgreSQL thật.
- Nếu mật khẩu chứa ký tự đặc biệt, cần URL-encode.
- **Không commit `.env`.** File này đã nằm trong `.gitignore`.
- Không chia sẻ connection string hoặc mật khẩu trong issue, chat hay log.

### 11.4 Migrations

Server tự động chạy migration khi khởi động:

```rust
static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
```

Không cần chạy migration thủ công. Tuy nhiên, nếu muốn kiểm tra riêng:

```bat
psql "%DATABASE_URL%" -f migrations/20261121023921_create_users.up.sql
```

Chỉ chạy migration thủ công khi bạn hiểu rõ thứ tự và trạng thái database. Không sửa migration đã được áp dụng; hãy tạo migration mới.

### 11.5 Chạy backend

Từ thư mục gốc:

```bat
cargo run -p server
```

Kết quả mong đợi:

```text
Connected to PostgreSQL!
Database migrations applied!
TeamSpace server running at http://127.0.0.1:3000
```

Kiểm tra health:

```bat
curl http://127.0.0.1:3000/health
curl http://127.0.0.1:3000/health/db
```

Kết quả:

```text
TeamSpace API is running!
TeamSpace database connected!
```

Server mặc định:

- Bind tại `127.0.0.1:3000`.
- Connection pool tối đa 5 kết nối.
- Tự chạy migration mỗi lần khởi động.

### 11.6 Chạy desktop client

Mở terminal thứ hai, từ thư mục gốc:

```bat
cargo run -p client
```

Client mặc định gọi:

```text
http://127.0.0.1:3000
```

Nếu backend chạy ở địa chỉ khác, đặt biến môi trường **trước khi build client**:

```powershell
$env:TEAMSPACE_API_URL = "http://127.0.0.1:3000"
cargo run -p client
```

Lưu ý: `TEAMSPACE_API_URL` được đọc tại **compile time** bằng `option_env!`. Sau khi đổi giá trị, cần build lại client. Nếu Cargo dùng lại binary cũ, chạy:

```bat
cargo clean -p client
cargo run -p client
```

### 11.7 Thứ tự chạy

```text
PostgreSQL → server → client
```

Client cần server đang chạy để đăng nhập và tải dữ liệu.

### 11.8 Biến môi trường

| Biến | Bắt buộc | Thành phần | Mô tả |
|---|---|---|---|
| `DATABASE_URL` | Có | Server | Connection string PostgreSQL |
| `TEAMSPACE_API_URL` | Không | Client | Base URL của API; mặc định `http://127.0.0.1:3000` |

---

<a id="su-dung"></a>
## 12. Hướng dẫn sử dụng

### 12.1 Tạo tài khoản

1. Mở client.
2. Chọn **Create an account**.
3. Nhập tên, email, mật khẩu (tối thiểu 8 ký tự).
4. Bấm **Create account**.

Sau khi đăng ký thành công, ứng dụng tự đăng nhập và chuyển tới Dashboard.

### 12.2 Đăng nhập

1. Nhập email và mật khẩu.
2. Bấm **Sign in**.

Nếu phiên hết hạn hoặc token không hợp lệ, ứng dụng quay về màn hình đăng nhập.

### 12.3 Tạo dự án

1. Tại Dashboard, bấm **New project**.
2. Nhập tên dự án (bắt buộc).
3. Nhập mô tả (tùy chọn).
4. Bấm **Create project**.

Dự án mới xuất hiện trong danh sách với role **Owner**.

### 12.4 Thêm thành viên

1. Mở dự án.
2. Trong panel **Members**, bấm **Add member**.
3. Nhập email của người đã có tài khoản TeamSpace.
4. Bấm **Add member**.

Người được thêm phải đăng ký trước. Nếu chưa có tài khoản, API trả `404`.

### 12.5 Tạo và quản lý task

1. Trong dự án, mở panel **Tasks**.
2. Bấm **New task**.
3. Nhập title, description, chọn status và assignee.
4. Bấm **Create task**.

Các thao tác khác:

- Đổi trạng thái nhanh bằng dropdown trên task row.
- Bấm **Edit** để sửa toàn bộ task.
- Owner có thể bấm **Delete** và xác nhận xóa.
- Dùng các nút filter để xem task theo trạng thái.

### 12.6 Thảo luận

1. Mở dự án.
2. Bấm **Open discussion**, hoặc chọn **Discussion** ở sidebar.
3. Chọn dự án trong danh sách conversation bên trái.
4. Nhập tin nhắn và bấm **Send message**.

Tin nhắn mới nhất hiển thị ở cuối. Cuộn lên đầu hoặc bấm **Load earlier messages** để tải trang cũ hơn.

Các hành động reply/reaction đã có API và component; giao diện hoàn chỉnh đang được tích hợp.

### 12.7 Đăng xuất

Bấm **Sign out** ở cuối sidebar. Token bị xóa khỏi bộ nhớ và session bị thu hồi phía server.

---

<a id="api"></a>
## 13. API Reference

### 13.1 Quy ước chung

- Base URL mặc định: `http://127.0.0.1:3000`
- Request/response: `application/json`
- Các endpoint bảo vệ yêu cầu header:

```http
Authorization: Bearer <token>
```

- Thời gian trả về dạng ISO 8601 / RFC 3339 UTC.
- Lỗi trả về cùng một shape:

```json
{
  "error": "invalid_request",
  "message": "name must not be empty"
}
```

### 13.2 Mã trạng thái

| Status | Ý nghĩa |
|---|---|
| `200 OK` | Thành công |
| `201 Created` | Tạo mới thành công |
| `400 Bad Request` | JSON sai hoặc dữ liệu không hợp lệ |
| `401 Unauthorized` | Thiếu/sai/hết hạn token |
| `403 Forbidden` | Có quyền xem nhưng không có quyền thực hiện |
| `404 Not Found` | Không tồn tại hoặc không có quyền truy cập |
| `409 Conflict` | Trùng email, trùng membership, xung đột trạng thái |
| `500 Internal Server Error` | Lỗi server |

### 13.3 Health

| Method | Path | Auth | Mô tả |
|---|---|---|---|
| `GET` | `/health` | Không | Kiểm tra API đang chạy |
| `GET` | `/health/db` | Không | Kiểm tra kết nối database |

### 13.4 Authentication

| Method | Path | Auth | Mô tả |
|---|---|---|---|
| `POST` | `/auth/register` | Không | Tạo tài khoản |
| `POST` | `/auth/login` | Không | Đăng nhập, nhận token |
| `POST` | `/auth/logout` | Có | Thu hồi session hiện tại |
| `GET` | `/auth/me` | Có | Lấy thông tin người dùng hiện tại |

#### Đăng ký

```http
POST /auth/register
Content-Type: application/json

{
  "email": "an@university.edu",
  "password": "matkhau123",
  "display_name": "An Nguyen"
}
```

Response `201`:

```json
{
  "id": 1,
  "email": "an@university.edu",
  "display_name": "An Nguyen",
  "created_at": "2026-12-04T09:00:00Z"
}
```

Giới hạn:

- `email`: tối đa 255 ký tự, được trim + lowercase.
- `display_name`: tối đa 100 ký tự, được trim.
- `password`: 8–1024 ký tự.

#### Đăng nhập

```http
POST /auth/login
Content-Type: application/json

{
  "email": "an@university.edu",
  "password": "matkhau123"
}
```

Response `200`:

```json
{
  "token": "64-hex-character-opaque-token",
  "expires_at": "2026-12-11T09:00:00Z"
}
```

Token chỉ được trả về **một lần**. Server chỉ lưu hash.

#### Người dùng hiện tại

```http
GET /auth/me
Authorization: Bearer <token>
```

Response `200`:

```json
{
  "id": 1,
  "email": "an@university.edu",
  "display_name": "An Nguyen",
  "created_at": "2026-12-04T09:00:00Z"
}
```

#### Đăng xuất

```http
POST /auth/logout
Authorization: Bearer <token>
```

Response `200`:

```json
{ "status": "logged_out" }
```

### 13.5 Projects

| Method | Path | Quyền | Mô tả |
|---|---|---|---|
| `GET` | `/projects` | Đã đăng nhập | Danh sách dự án sở hữu/tham gia |
| `POST` | `/projects` | Đã đăng nhập | Tạo dự án |
| `GET` | `/projects/{project_id}` | Owner/Member | Xem dự án |
| `PATCH` | `/projects/{project_id}` | Owner | Cập nhật dự án |
| `DELETE` | `/projects/{project_id}` | Owner | Xóa dự án |

#### Tạo dự án

```http
POST /projects
Authorization: Bearer <token>
Content-Type: application/json

{
  "name": "Capstone research project",
  "description": "Nghiên cứu về biến đổi khí hậu."
}
```

Response `201`:

```json
{
  "id": 10,
  "name": "Capstone research project",
  "description": "Nghiên cứu về biến đổi khí hậu.",
  "owner_id": 1,
  "created_at": "2026-12-04T09:10:00Z",
  "updated_at": "2026-12-04T09:10:00Z"
}
```

#### Cập nhật dự án

```http
PATCH /projects/10
Authorization: Bearer <token>
Content-Type: application/json

{
  "name": "Capstone research project v2",
  "description": null
}
```

Quy tắc:

- Bỏ `name` → giữ nguyên.
- `description: null` → xóa mô tả.
- Bỏ `description` → giữ nguyên.
- Phải cung cấp ít nhất một trường.

### 13.6 Members

| Method | Path | Quyền | Mô tả |
|---|---|---|---|
| `GET` | `/projects/{project_id}/members` | Owner/Member | Danh sách thành viên |
| `POST` | `/projects/{project_id}/members` | Owner | Thêm thành viên bằng email |
| `DELETE` | `/projects/{project_id}/members/{user_id}` | Owner | Xóa thành viên |

#### Thêm thành viên

```http
POST /projects/10/members
Authorization: Bearer <token>
Content-Type: application/json

{
  "email": "binh@university.edu"
}
```

Response `201`:

```json
{
  "user_id": 2,
  "email": "binh@university.edu",
  "display_name": "Binh Tran",
  "role": "member",
  "joined_at": "2026-12-04T09:15:00Z"
}
```

Lỗi thường gặp:

- `404`: không có tài khoản với email đó.
- `409`: người đó đã là member, hoặc là owner.
- `403`: người gọi không phải owner.

### 13.7 Tasks

| Method | Path | Quyền | Mô tả |
|---|---|---|---|
| `GET` | `/projects/{project_id}/tasks` | Owner/Member | Danh sách task |
| `POST` | `/projects/{project_id}/tasks` | Owner/Member | Tạo task |
| `GET` | `/projects/{project_id}/tasks/{task_id}` | Owner/Member | Xem task |
| `PATCH` | `/projects/{project_id}/tasks/{task_id}` | Owner/Member | Cập nhật task |
| `DELETE` | `/projects/{project_id}/tasks/{task_id}` | Owner | Xóa task |

#### Tạo task

```http
POST /projects/10/tasks
Authorization: Bearer <token>
Content-Type: application/json

{
  "title": "Draft the outline",
  "description": "Write the first version of the outline.",
  "assignee_id": 2
}
```

Response `201`:

```json
{
  "id": 100,
  "project_id": 10,
  "title": "Draft the outline",
  "description": "Write the first version of the outline.",
  "status": "todo",
  "assignee_id": 2,
  "created_at": "2026-12-04T09:20:00Z",
  "updated_at": "2026-12-04T09:20:00Z"
}
```

#### Cập nhật task

```http
PATCH /projects/10/tasks/100
Authorization: Bearer <token>
Content-Type: application/json

{
  "status": "in_progress",
  "assignee_id": null
}
```

Quy tắc:

- `status` chỉ nhận `todo`, `in_progress`, `done`.
- `description: null` → xóa mô tả.
- `assignee_id: null` → bỏ gán.
- Bỏ trường → giữ nguyên.
- Assignee mới phải là participant của dự án.
- Phải cung cấp ít nhất một trường.

### 13.8 Discussion

| Method | Path | Quyền | Mô tả |
|---|---|---|---|
| `GET` | `/projects/{project_id}/discussion/messages` | Owner/Member | Lấy trang tin nhắn mới nhất |
| `POST` | `/projects/{project_id}/discussion/messages` | Owner/Member | Gửi tin nhắn |
| `PUT` | `/projects/{project_id}/discussion/messages/{message_id}/reactions` | Owner/Member | Thêm reaction |
| `DELETE` | `/projects/{project_id}/discussion/messages/{message_id}/reactions` | Owner/Member | Xóa reaction |

#### Lấy tin nhắn

```http
GET /projects/10/discussion/messages
Authorization: Bearer <token>
```

Response `200`:

```json
{
  "messages": [
    {
      "id": 42,
      "project_id": 10,
      "author_id": 1,
      "author_name": "An Nguyen",
      "content": "Mình đã xong phần mở đầu.",
      "created_at": "2026-12-04T09:30:00Z",
      "reply_to_message_id": null,
      "reply_to_author_name": null,
      "reply_to_content": null,
      "reactions": [
        {
          "emoji": "👍",
          "count": 2,
          "reacted_by_me": true
        }
      ]
    }
  ],
  "next_cursor": "1733304600000000:42"
}
```

Tải trang cũ hơn:

```http
GET /projects/10/discussion/messages?cursor=1733304600000000:42
Authorization: Bearer <token>
```

`next_cursor` là opaque; client chỉ cần truyền lại nguyên giá trị.

#### Gửi tin nhắn

```http
POST /projects/10/discussion/messages
Authorization: Bearer <token>
Content-Type: application/json

{
  "content": "Mình sẽ gửi bản nháp tối nay.",
  "reply_to_message_id": 42
}
```

- `content`: bắt buộc, tối đa 2000 ký tự.
- `reply_to_message_id`: tùy chọn; phải thuộc cùng dự án.

Response `201` là một `DiscussionMessage` đầy đủ.

#### Thêm reaction

```http
PUT /projects/10/discussion/messages/42/reactions
Authorization: Bearer <token>
Content-Type: application/json

{
  "emoji": "👍"
}
```

Response `200`:

```json
{
  "reactions": [
    { "emoji": "👍", "count": 3, "reacted_by_me": true }
  ]
}
```

Emoji hợp lệ: `👍`, `❤️`, `😂`, `🎉`, `👀`.

#### Xóa reaction

```http
DELETE /projects/10/discussion/messages/42/reactions
Authorization: Bearer <token>
Content-Type: application/json

{
  "emoji": "👍"
}
```

Lưu ý: endpoint này dùng `DELETE` **có body**. Một số HTTP client bỏ body của `DELETE`; hãy kiểm tra lại nếu gặp lỗi `400`.

### 13.9 Ma trận quyền

| Hành động | Owner | Member | Người ngoài |
|---|---:|---:|---:|
| Xem dự án / members / tasks / discussion | ✅ | ✅ | 404 |
| Tạo / sửa dự án | ✅ | 403 | 404 |
| Xóa dự án | ✅ | 403 | 404 |
| Thêm / xóa member | ✅ | 403 | 404 |
| Tạo / sửa task | ✅ | ✅ | 404 |
| Xóa task | ✅ | 403 | 404 |
| Gửi tin nhắn / reaction | ✅ | ✅ | 404 |
| Xem task của dự án khác | 404 | 404 | 404 |

---

<a id="du-lieu"></a>
## 14. Mô hình dữ liệu

### 14.1 Bảng chính

| Bảng | Mục đích | Ràng buộc quan trọng |
|---|---|---|
| `users` | Tài khoản người dùng | `email` unique theo `lower(email)`; `password_hash` là Argon2id PHC |
| `sessions` | Session opaque | `token_hash` unique; `user_id` cascade khi xóa user |
| `projects` | Dự án | `owner_id` → `users` `ON DELETE RESTRICT`; name không rỗng; description ≤ 2000 |
| `project_members` | Thành viên ngoài owner | PK `(project_id, user_id)`; cascade khi xóa project/user |
| `tasks` | Nhiệm vụ | `project_id` cascade; `assignee_id` `ON DELETE SET NULL`; status có CHECK |
| `discussion_messages` | Tin nhắn dự án | `project_id` cascade; `author_id` `ON DELETE RESTRICT`; content ≤ 2000 |
| `discussion_message_reactions` | Reaction | unique `(project_id, message_id, user_id, emoji)`; cascade theo message/user |

### 14.2 Chi tiết quan trọng

#### Users

```text
id, email, password_hash, display_name, created_at, updated_at
```

- Email được normalize trước khi ghi.
- Unique index `users_email_lower_key ON users (lower(email))`.
- Không lưu plaintext password.

#### Sessions

```text
id, user_id, token_hash, created_at, expires_at
```

- `token_hash` unique.
- Index `sessions_user_id_idx` cho việc xóa/xác định session theo user.
- Token thô không bao giờ được lưu.

#### Projects

```text
id, name, description, owner_id, created_at, updated_at
```

- Owner là nguồn sự thật duy nhất.
- Index `projects_owner_created_at_idx` phục vụ list và foreign-key check.
- Xóa user đang sở hữu project bị chặn bởi `ON DELETE RESTRICT`.

#### Project members

```text
project_id, user_id, created_at
```

- Composite PK chống trùng membership.
- Index `project_members_user_id_idx` phục vụ “projects this user belongs to”.
- Owner không được lưu ở đây.

#### Tasks

```text
id, project_id, title, description, status, assignee_id, created_at, updated_at
```

- `status IN ('todo', 'in_progress', 'done')`.
- Index `tasks_project_created_at_idx` cho list theo project.
- Index `tasks_assignee_id_idx` cho unassign và foreign-key check.
- Assignee phải là participant; rule này được enforce trong cùng câu SQL với thao tác ghi.

#### Discussion messages

```text
id, project_id, author_id, content, created_at, reply_to_message_id
```

- Composite unique `(project_id, id)` để reply không vượt project.
- Composite FK `(project_id, reply_to_message_id)` → `(project_id, id)`.
- Index `discussion_messages_project_created_idx` cho phân trang.
- `author_id` dùng `ON DELETE RESTRICT` để không mất lịch sử tác giả.

#### Reactions

```text
project_id, message_id, user_id, emoji
```

- FK `(project_id, message_id)` → `discussion_messages (project_id, id)` cascade.
- Emoji bị giới hạn bởi CHECK.
- Unique constraint đảm bảo mỗi người chỉ reaction một lần với mỗi emoji trên mỗi message.

### 14.3 Migrations

| Migration | Nội dung |
|---|---|
| `20261121023921_create_users` | Bảng users ban đầu |
| `20261122115939_users_email_case_insensitive_unique` | Unique index `lower(email)`, normalize dữ liệu cũ |
| `20261123120000_create_sessions` | Session opaque |
| `20261125120000_create_projects` | Projects + ownership |
| `20261126120000_create_project_members` | Membership |
| `20261128120000_create_tasks` | Tasks + status + assignee |
| `20261203120000_create_discussion_messages` | Discussion messages |
| `20261204120000_add_discussion_replies_reactions` | Reply + reactions |

Mỗi migration đều có `.up.sql` và `.down.sql`.

---

<a id="bao-mat"></a>
## 15. Mô hình bảo mật

### Xác thực

- Mật khẩu: **Argon2id**, salt ngẫu nhiên cho mỗi lần hash.
- Password hash chỉ nằm trong database và code auth; không bao giờ trả về client.
- Session token: 32 byte ngẫu nhiên từ OS CSPRNG, hex 64 ký tự.
- Server chỉ lưu SHA-256 của token.
- Session hết hạn sau 7 ngày.
- Logout xóa session khỏi database.

### Phân quyền

- Mọi endpoint dự án đều yêu cầu `AuthUser`.
- Quyền được kiểm tra ở backend, không tin dữ liệu role/id từ client.
- Owner được xác định từ `projects.owner_id`.
- Member được xác định từ `project_members`.
- Người ngoài nhận `404` cho resource không được phép xem.
- Member nhận `403` khi cố làm hành động owner-only trên dự án họ đã thấy.

### Bảo vệ dữ liệu

- Tất cả query dùng parameter binding của SQLx.
- Error response dùng message tĩnh, không chứa SQL hay chi tiết database.
- Log database chỉ ghi SQLSTATE.
- Không log password, token, Authorization header hay nội dung `.env`.
- `.env` bị gitignore.
- Client giữ token trong bộ nhớ, không ghi ra disk.
- Khi app đóng, token bị mất; người dùng phải đăng nhập lại.

### Giới hạn đầu vào

| Trường | Giới hạn |
|---|---|
| Email | 255 ký tự |
| Display name | 100 ký tự |
| Password | 8–1024 ký tự |
| Project name | 120 ký tự |
| Project description | 2000 ký tự |
| Task title | 200 ký tự |
| Task description | 2000 ký tự |
| Discussion content | 2000 ký tự |
| Reaction | 5 emoji cố định |
| Session token | tối đa 128 ký tự khi nhận |

### Chưa có trong phiên bản hiện tại

- Rate limiting.
- CORS (client desktop không cần).
- TLS termination.
- Email verification.
- Password reset.
- OAuth.
- CSRF protection (không dùng cookie session).
- Audit log đầy đủ.

---

<a id="kiem-thu"></a>
## 16. Kiểm thử & validation

### 16.1 Chạy toàn bộ validation

Từ thư mục gốc:

```bat
cargo fmt --all
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo build -p server
cargo build -p client
```

### 16.2 Integration test

Integration test nằm trong `apps/server/tests/`:

- `registration.rs`
- `login.rs`
- `projects.rs`
- `members.rs`
- `tasks.rs`
- `discussion.rs`
- `email_uniqueness.rs`

Test harness:

- Dùng `DATABASE_URL` từ `.env` hoặc môi trường.
- Tạo **schema tạm** cho từng test.
- Áp dụng toàn bộ migration thật lên schema tạm.
- Chạy router in-process bằng `tower::ServiceExt::oneshot`.
- Drop schema sau khi test xong.
- Không chạm vào schema `public`.

Nếu `DATABASE_URL` không được đặt, các test cần database sẽ **skip** thay vì fail.

### 16.3 Chạy test với database

Đảm bảo PostgreSQL đang chạy và `.env` có `DATABASE_URL`, sau đó:

```bat
cargo test --workspace
```

Chỉ chạy test server:

```bat
cargo test -p server
```

Chỉ chạy một file test:

```bat
cargo test -p server --test discussion
```

### 16.4 Kiểm tra migration

```bat
git diff --check
git status
```

Khi thay đổi schema:

- Tạo migration mới, không sửa migration đã áp dụng.
- Có đủ `.up.sql` và `.down.sql`.
- Kiểm tra down migration an toàn.
- Chạy test trên schema tạm, không chạy thử phá hoại trên `public`.

---

<a id="khac-phuc"></a>
## 17. Troubleshooting

### `DATABASE_URL must be set in .env`

- Chưa tạo `.env` hoặc biến chưa có.
- Kiểm tra file `.env` ở thư mục gốc.
- Đảm bảo chạy server từ workspace root.

### `Failed to connect to PostgreSQL`

- PostgreSQL chưa chạy.
- Sai host/port/user/password.
- Database `teamspace` chưa tồn tại.
- Mật khẩu có ký tự đặc biệt chưa URL-encode.

Kiểm tra:

```bat
pg_isready -h 127.0.0.1 -p 5432
```

### `Failed to run database migrations`

- Database user không có quyền tạo bảng/index.
- Migration bị lỗi giữa chừng.
- Đang trỏ nhầm database.

Đọc log lỗi thật, kiểm tra trạng thái schema. Không xóa hoặc reset database khi chưa có phép.

### Port 3000 đang bị chiếm

Kiểm tra process:

```powershell
Get-NetTCPConnection -LocalPort 3000
```

Chỉ dừng đúng process của server cũ. Không kill process không liên quan.

Port hiện được hardcode trong `apps/server/src/main.rs`; muốn đổi cần sửa code và build lại.

### Client mở nhưng không tải dữ liệu

- Server chưa chạy.
- `TEAMSPACE_API_URL` sai và đã build client trước đó.
- Đổi biến môi trường nhưng Cargo dùng binary cũ.

Thử:

```bat
cargo clean -p client
cargo run -p client
```

### Client không mở trên Windows

- Thiếu **WebView2 Runtime**.
- Cài WebView2 Evergreen Runtime rồi chạy lại.

### Test bị skip

- `DATABASE_URL` chưa được đặt.
- `.env` không nằm ở thư mục gốc.
- PostgreSQL không chạy.

### Đăng nhập trả `401`

- Sai mật khẩu hoặc email chưa tồn tại; server cố tình trả cùng một lỗi.
- Session hết hạn sau 7 ngày.
- Token bị mất sau khi đóng app.

### `409` khi thêm thành viên

- Email đã là member.
- Email là owner của dự án.
- Email đã được dùng để đăng ký tài khoản khác.

### `404` khi thêm thành viên

- Chưa có tài khoản với email đó.
- Người đó phải đăng ký trước.

### `DELETE reaction` trả `400`

- Một số HTTP client bỏ body của `DELETE`.
- Gửi lại với body JSON `{ "emoji": "👍" }`.

---

<a id="gioi-han"></a>
## 18. Giới hạn hiện tại

Đây là các giới hạn có chủ ý hoặc chưa hoàn thiện, không phải cam kết production:

- **Token chỉ nằm trong bộ nhớ:** đóng app là đăng xuất; chưa có “remember me”.
- **Chưa có refresh token:** session cố định 7 ngày.
- **Chưa có email verification / password reset.**
- **Chưa có OAuth Google/Facebook.**
- **Chưa có luồng invitation:** owner thêm trực tiếp bằng email đã đăng ký.
- **Chưa có deliverables / upload file / object storage.**
- **Chưa có review workflow.**
- **Chưa có notifications.**
- **Dashboard hiện là danh sách dự án,** chưa có task của tôi, deadline, quá hạn, activity.
- **Task chỉ có 3 trạng thái,** chưa có deadline, priority, checklist.
- **Discussion chưa realtime:** cần gửi tin hoặc điều hướng để thấy dữ liệu mới.
- **Reply/reaction UI đang hoàn thiện:** backend API và component đã có.
- **Chưa có tìm kiếm, Kanban, activity timeline, direct message.**
- **Chưa có localization:** text UI hiện là tiếng Anh.
- **Chưa có theme switcher:** giao diện hiện dùng một theme sáng.
- **Server bind localhost:** chưa cấu hình cho production/TLS.
- **Không có CORS:** phù hợp desktop client; cần thêm nếu build web client.
- **Không có rate limiting.**
- **`crates/common` là placeholder.**
- **`docs/` chưa có nội dung.**
- **Chưa có file `LICENSE` vật lý,** dù workspace khai báo MIT.

---

<a id="dong-gop"></a>
## 19. Đóng góp

### Quy ước chung

- Giữ kiến trúc **modular monolith**.
- Không thêm dependency lớn nếu không có lý do rõ ràng.
- Không sửa migration đã áp dụng; tạo migration mới.
- Mọi thay đổi schema cần đủ `.up.sql` và `.down.sql`.
- Không commit `.env`, secret, token hay password.
- Giữ authorization ở backend; không tin role/id từ client.
- Viết test cho behavior quan trọng và ranh giới quyền.

### Trước khi gửi thay đổi

```bat
cargo fmt --all
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo build -p server
```

Với thay đổi frontend, build thêm client:

```bat
cargo build -p client
```

### Commit message

Theo Conventional Commits:

```text
feat(auth): implement login and session management
feat(tasks): add task discussion API
fix(auth): reject expired sessions
refactor(server): simplify error handling
```

### Quy trình

1. Tạo branch cho tính năng/sửa lỗi.
2. Implement thay đổi nhỏ, có thể kiểm thử.
3. Chạy validation.
4. Review diff, đảm bảo không có file nhạy cảm.
5. Commit với message rõ ràng.
6. Push và mở pull request.

---

<a id="license"></a>
## 20. Giấy phép

Dự án khai báo giấy phép **MIT** trong `Cargo.toml` của workspace.

Nếu publish hoặc phân phối rộng rãi, nên bổ sung file `LICENSE` ở thư mục gốc.

---

<a id="tai-lieu"></a>
## 21. Tài liệu tham khảo

- [`MVP Product Requirements Document.md`](MVP%20Product%20Requirements%20Document.md) — yêu cầu sản phẩm, backlog, roadmap MVP.
- [`Product Strategy v2.md`](Product%20Strategy%20v2.md) — định vị, USP, chiến lược sản phẩm.
- [`AGENTS.md`](AGENTS.md) — quy ước phát triển và vận hành dự án.
- [`migrations/`](migrations/) — toàn bộ schema và thay đổi database.
- [`apps/server/tests/`](apps/server/tests/) — integration test và test harness.
- [`apps/client/src/`](apps/client/src/) — cấu trúc UI desktop.

---

## Tóm tắt nhanh

```text
TeamSpace = Dioxus desktop + Axum API + PostgreSQL
Workflow   = Project → Tasks → Discussion → Deliverables → Review → Completion
Hiện có    = Auth, Projects, Members, Tasks, Project Discussion
Tiếp theo  = Deliverables, Review, Dashboard, Notifications, Settings
```

Nếu bạn chỉ muốn chạy thử nhanh:

```bat
:: 1. Bật PostgreSQL
:: 2. Tạo database teamspace
:: 3. Tạo .env với DATABASE_URL
cargo run -p server
:: Mở terminal khác
cargo run -p client
```
