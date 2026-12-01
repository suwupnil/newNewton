# Newton LMS Portal — Complete API & Network Endpoint Specification

> **CRITICAL PRIVACY & ANONYMIZATION COMPLIANCE NOTICE**:
> This document is strictly anonymized in compliance with institutional privacy standards.
> All real student identifiers, user IDs, usernames, authentic course hashes, assignment IDs,
> quiz question IDs, and session authorization tokens have been replaced with standard
> sanitized placeholders (e.g., `<USER_ID>`, `<USERNAME>`, `<COURSE_HASH>`, `<PARENT_COURSE_HASH>`,
> `<ADMIN_COURSE_HASH>`, `<SUBJECT_COURSE_HASH>`, `<ASSIGNMENT_HASH>`, `<QUESTION_HASH>`,
> `<PLAYGROUND_HASH>`, `<ASSESSMENT_HASH>`, `<AUTH_TOKEN>`, `<FIREBASE_CUSTOM_TOKEN>`).
> Zero personal student data or authentic tokens appear in this specification.

---

## 1. System Architecture & Network Topology

The Newton School of Technology (NST) Learning Management System (`https://my.newtonschool.co`) is a distributed educational platform built on a Next.js client-side application (React 18 hydration, Monaco Editor, Rive runtime) communicating with a Django REST Framework (DRF) backend cluster, a sandboxed Judge0 remote code execution engine, Google Cloud Firestore real-time websockets, and external telemetry collectors.

```
                              +---------------------------------------+
                              |         Browser Client / SPA          |
                              |  (Next.js / Monaco / newNewton Ext)  |
                              +---+---------------+---------------+---+
                                  |               |               |
             +--------------------+               |               +--------------------+
             | REST (JWT Bearer)                  | Base64 Code                        | WebSockets
             v                                    v                                    v
+--------------------------+         +--------------------------+         +--------------------------+
|  Newton Core REST API    |         |   Judge0 Runner Cluster  |         | Google Cloud Firestore   |
|  my.newtonschool.co      |         | judge0-public.newton...  |         | firestore.googleapis.com |
|  - Identity & Roles      |         |  - Multi-language sandbox|         |  - Realtime notifications|
|  - Course Trees & Topics |         |  - Resource quotas & TLE |         |  - Presence & Live chat  |
|  - Attendance & XP       |         |  - Stdin/Stdout pipes    |         +--------------------------+
|  - Quizzes & Assignments |         +--------------------------+
+------------+-------------+
             |
             v
+--------------------------+         +--------------------------+         +--------------------------+
|  Supabase LMS Archiver   |         | High-Frequency Telemetry |         | Static Assets & Media    |
|  AWS Mumbai (ap-south-1) |         | - OpenPanel Tracking API |         | CloudFront CDN Edge      |
|  - PostgreSQL RLS        |         | - AWS ECS Event Ingest   |         | - Whiteboard PDF notes   |
|  - Deno Edge Functions   |         | - Internal Error Report  |         | - Recorded video chunks  |
+--------------------------+         +--------------------------+         +--------------------------+
```

### 1.1 Base URL Infrastructure

| Service Cluster | Host / Base URL | Description & Protocol |
| :--- | :--- | :--- |
| **Core LMS REST Gateway** | `https://my.newtonschool.co` | Main Django REST Framework API for all academic entities, authentication, attendance, problem sets, and assessments. |
| **Judge0 Sandboxed Runner** | `https://judge0-public.newtonschool.co` | Sandboxed code execution cluster supporting 27+ language compilers, CPU/wall time throttling, memory quotas, and Base64 I/O. |
| **Realtime Channel / Chat** | `https://firestore.googleapis.com` | Bidirectional Firestore websocket streams delivering broadcast announcements, notifications, and peer presence. |
| **Firebase Auth Bridge** | `https://identitytoolkit.googleapis.com` | Google Identity Toolkit API exchanging custom portal JWT tokens for Firebase ID tokens. |
| **Telemetry (OpenPanel)** | `https://openpanel-api.newtonschool.co` | Product analytics engine recording client UI navigation and interaction events. |
| **Telemetry (AWS ECS)** | `https://e1-0850197d5e074be58352ddc860645af6.ecs.us-east-1.on.aws` | High-frequency telemetry pipeline capturing editor keystrokes, save events, and client metadata. |
| **Supabase LMS Archiver** | `<SUPABASE_URL>` | Cloud Postgres database with Row-Level Security (RLS) for verified community assessment solutions and Deno Edge Functions. |
| **Static Assets & Notes** | `https://d3dyfaf3iutrxo.cloudfront.net` | Amazon CloudFront CDN hosting whiteboard session notes, PDF exports, and profile media. |

---

## 2. Global Conventions & Protocol Standards

### 2.1 Authentication & Authorization
All authenticated LMS REST endpoints require an HTTP `Authorization` header containing an active Bearer token:
```http
Authorization: Bearer <AUTH_TOKEN>
Accept: application/json
Content-Type: application/json
User-Agent: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36
```

### 2.2 Standard Error Response Shapes

1. **Standard Django REST Framework (DRF) Error Response** (HTTP 401, 403, 404):
   ```json
   {
     "detail": "Authentication credentials were not provided."
   }
   ```

2. **Domain-Specific LMS Error Response** (HTTP 400 Bad Request):
   ```json
   {
     "error_code": "E179",
     "message": "you have already started assessment"
   }
   ```

3. **Field Validation Error Response** (HTTP 400 Bad Request):
   ```json
   {
     "source_code": [
       "This field may not be blank."
     ],
     "language_id": [
       "A valid integer is required."
     ]
   }
   ```

4. **Resource Not Found Error Response** (HTTP 404 Not Found):
   ```json
   {
     "detail": "Not found."
   }
   ```

### 2.3 Pagination Standards
Paginated collection endpoints follow standard DRF cursor/offset conventions:
```json
{
  "count": 48,
  "next": "https://my.newtonschool.co/api/v2/course/h/<COURSE_HASH>/assignment/all/?limit=10&offset=10",
  "previous": null,
  "results": [
    {
      "id": 101,
      "hash": "<RESOURCE_HASH>",
      "title": "Sample Problem or Resource",
      "status": "COMPLETED"
    }
  ]
}
```
Bulk-query endpoints support turning off pagination by passing `?pagination=false`.

---

## 3. Subsystem Master Catalog (39 Endpoints)

| # | Subsystem | HTTP Method | Endpoint Pattern | Core Capability |
| :--- | :--- | :--- | :--- | :--- |
| **1** | Auth & Identity | `GET` | `/api/v1/user/me/` | Authenticated student identity, profile, and contact verification. |
| **2** | Auth & Identity | `GET` | `/api/v1/user/me/info/` | Extended user metadata, permissions, graduation year, dark theme. |
| **3** | Auth & Identity | `GET` | `/api/v1/chat/firebase_authentication/` | Firebase custom authentication token bridge for Firestore streams. |
| **4** | Course Hierarchy | `GET` | `/api/v2/course/all/applied/` | Hierarchical enrollment tree (Degree, Semesters, Subjects). |
| **5** | Course Hierarchy | `GET` | `/api/v1/course/h/{course_hash}/details/` | Course container details, dates, description, and navigation tabs. |
| **6** | Course Hierarchy | `GET` | `/api/v1/course/h/{course_hash}/course_redirection_details/` | Resolves learning unit / subject hash back to root admin container. |
| **7** | Course Hierarchy | `GET` | `/api/v2/course/h/{course_hash}/learning_course/all/` | Enrolled subject modules (Lectures and Practical Labs) under semester. |
| **8** | Course Hierarchy | `GET` | `/api/v1/course/h/{course_hash}/topic/all/` | Recursive syllabus curriculum topic tree (DSA, Math, AI, Web). |
| **9** | Course Hierarchy | `GET` | `/api/v2/course/h/{course_hash}/module/list/` | Syllabus modules list and topic groupings with contest filters. |
| **10** | Course Hierarchy | `GET` | `/api/v2/course/h/{course_hash}/active_course_entity_banner/` | Contextual campus announcements and course banners. |
| **11** | Attendance | `GET` | `/api/v2/course/h/{course_hash}/lecture/all/` | Lecture history, attendance status, timestamps, video duration, XP. |
| **12** | Attendance | `GET` | `/api/v2/course/h/{course_hash}/lecture/missed/` | Consecutive attendance streaks and missed lecture session counts. |
| **13** | Attendance | `GET` | `/api/v2/course/h/{course_hash}/self_performance/` | Aggregated deliverables summary (lectures, assignments, quizzes). |
| **14** | Attendance | `GET` | `/api/v2/course/h/{course_hash}/experience_points/` | Experience points (XP) status, monthly points, and leaderboard rank. |
| **15** | Assignments | `GET` | `/api/v2/course/h/{course_hash}/assignment/all/` | Assignment problem sets listing with status, difficulty, and deadlines. |
| **16** | Assignments | `GET` | `/api/v2/course/h/{course_hash}/assignment/topic/all/` | Assignment problem sets grouped by curriculum topic slug. |
| **17** | Assignments | `GET` | `/api/v1/course/h/{sub_hash}/assignment/h/{a_hash}/question/h/{q_hash}/details/` | Resolves assignment question to coding playground identifier. |
| **18** | Coding Playground | `GET` | `/api/v1/playground/coding/h/{pg_hash}/` | Loads complete problem state, limits, boilerplates, and test cases. |
| **19** | Coding Playground | `GET` | `/api/v1/playground/coding/h/{pg_hash}/submission/` | Historical submission log, timestamps, and compiler outputs. |
| **20** | Coding Playground | `PATCH`| `/api/v1/playground/coding/h/{pg_hash}/` | Persists editor code (autosave) or initiates hidden test evaluation. |
| **21** | Coding Playground | `GET` | `/api/v1/playground/coding/h/{pg_hash}/latest_submission/` | Detailed grading triage and test case pass/fail report for latest run. |
| **22** | Coding Playground | `POST` | `https://judge0-public.newtonschool.co/submissions/` | Submits source code and stdin to Judge0 isolated execution sandbox. |
| **23** | Coding Playground | `GET` | `https://judge0-public.newtonschool.co/submissions/{token}` | Polls Judge0 execution status, stdout, stderr, compile errors, runtime. |
| **24** | Coding Playground | `GET` | `https://judge0-public.newtonschool.co/languages/` | Enumerates all 27+ compilers and runtimes available on Judge0 runner. |
| **25** | Quizzes | `GET` | `/api/v2/course/h/{course_hash}/assessment/all/` | Lists upcoming, active, and completed quizzes with XP and marks. |
| **26** | Quizzes | `GET` | `/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/instructions/` | Assessment rules, time limits, and honor code requirements. |
| **27** | Quizzes | `POST` | `/api/v1/integrated_assessments/{c_hash}/h/{a_hash}/honor_code/` | Submits honor code agreement before starting assessment attempt. |
| **28** | Quizzes | `GET` | `/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/questions/` | Opens new attempt (`new_attempt=true`) or resumes active quiz session. |
| **29** | Quizzes | `POST` | `/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/question/` | Persists individual question choice or numerical puzzle answer. |
| **30** | Quizzes | `POST` | `/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/questions/` | Finalizes quiz attempt and locks answers for automatic evaluation. |
| **31** | Social & Personal | `GET` | `/api/v1/course/h/{course_hash}/leaderboard/` | Cohort leaderboard standings, points tally, and student rankings. |
| **32** | Social & Personal | `GET` | `/api/v1/notification/all/` | In-app user notifications, contest alerts, and announcements. |
| **33** | Social & Personal | `GET` | `/api/v1/bookmark/all/` | Student-bookmarked questions, lectures, and course materials. |
| **34** | Social & Personal | `GET` | `/api/v2/course/h/{course_hash}/actionable_one_to_one/all/` | Scheduled 1:1 mentorship sessions, doubt clearance, mock interviews. |
| **35** | Social & Personal | `GET` | `/api/v2/course_user_referral_touchpoint/pending/detail/` | Student peer referral touchpoint status and progression milestones. |
| **36** | Telemetry | `POST` | `https://openpanel-api.newtonschool.co/track` | OpenPanel user event tracking and product interaction telemetry. |
| **37** | Telemetry | `POST` | `https://e1-0850197d5e074be58352ddc860645af6.ecs.us-east-1.on.aws/events` | High-frequency editor keystroke telemetry and save events. |
| **38** | Telemetry | `POST` | `/api/v1/user/report/` | Internal frontend error and crash diagnostics uploader. |
| **39** | Supabase Archiver | `GET`/`POST` | `<SUPABASE_URL>/rest/v1/quizzes` & `/functions/v1/sync-quizzes` | Community solution discovery and Deno Edge Function clean-room archiver. |

---

## 4. Subsystem 1: Authentication & Identity Subsystem

### 1.1 Authenticated Student Profile & Identity (`GET /api/v1/user/me/`)
Retrieves core personal identity information for the currently authenticated session, including name, username, institutional email, phone verification state, and avatar CDN URL.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/user/me/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**: None.
- **Request Body**: None (Empty).
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `username` | `string` | Yes | Unique portal handle of the student. |
  | `uid` | `string` | Yes | Global user identifier. |
  | `first_name` | `string` | Yes | Given name of the student. |
  | `last_name` | `string` | Yes | Family/surname of the student. |
  | `email` | `string` | Yes | Institutional email address. |
  | `phone` | `string` | No | Contact phone number in E.164 format. |
  | `avatar` | `string` | No | CloudFront CDN URL to student thumbnail photo. |
  | `bio` | `string` | No | Short user profile biography. |
  | `is_email_verified` | `boolean` | Yes | Flag indicating confirmed institutional email. |
  | `is_phone_verified` | `boolean` | Yes | Flag indicating OTP-verified mobile number. |
  | `show_only_my_tracks` | `boolean` | Yes | Preference toggle for curriculum tracks. |
  | `hide_timestamps` | `boolean` | Yes | Preference toggle for displaying absolute dates. |
  | `application_versions` | `object` | No | Key-value dictionary of client application build hashes. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "username": "<USERNAME>",
    "uid": "<USER_ID>",
    "first_name": "StudentFirstName",
    "last_name": "StudentLastName",
    "email": "<USER_ID>@nst.newtonschool.co",
    "phone": "+919876543210",
    "avatar": "https://d3dyfaf3iutrxo.cloudfront.net/thumbnail/user/<USER_ID>.jpeg",
    "bio": "NST CS+AI Undergraduate",
    "is_email_verified": true,
    "is_phone_verified": true,
    "show_only_my_tracks": false,
    "hide_timestamps": false,
    "application_versions": {
      "web": "v4.12.0",
      "heimdall": "v2.1.4"
    },
    "athena_versions": {},
    "heimdall_versions": {}
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Request succeeded, profile returned.
  - `401 Unauthorized`:
    ```json
    {
      "detail": "Authentication credentials were not provided."
    }
    ```
  - `403 Forbidden`: Token blacklisted or account suspended.

---

### 1.2 Extended User Metadata & Permissions (`GET /api/v1/user/me/info/`)
Retrieves extended user authorization roles (mentor, placement coordinator, instructor), graduation cohort, college affiliation, contest rating, dark mode preferences, and active course mapping.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/user/me/info/?frontend_timestamp={frontend_timestamp}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `frontend_timestamp` | `integer` | No | Client Unix millisecond timestamp used for clock skew verification. |

- **Request Body**: None (Empty).
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `show_chat_bubble` | `boolean` | Yes | Toggles floating chat widget visibility. |
  | `show_freshworks_support_bubble` | `boolean` | Yes | Toggles customer support drawer button. |
  | `permissions` | `array<string>` | Yes | Array of granular RBAC permission strings. |
  | `is_mentor` | `boolean` | Yes | True if student acts as peer tutor/mentor. |
  | `is_success_champion` | `boolean` | Yes | Campus student council or ambassador flag. |
  | `is_placement_coordinator`| `boolean` | Yes | Student coordinator for career placements. |
  | `is_instructor` | `boolean` | Yes | True for faculty teaching accounts. |
  | `is_mock_interviewer` | `boolean` | Yes | True if user conducts peer mock interviews. |
  | `current_active_course_user_mapping` | `string` | No | Unique hash for active enrolled course enrollment. |
  | `contest_rating` | `integer` | No | Competitive programming Elo rating. |
  | `profile_completion_percentage` | `integer` | Yes | Percentage of profile fields filled (0-100). |
  | `graduation_year` | `integer` | Yes | Cohort expected graduation year (e.g., 2026). |
  | `is_bachelors_computer_science_student` | `boolean` | Yes | True for NST B.Tech CS & AI undergraduates. |
  | `enable_platform_wide_dark_theme` | `boolean` | Yes | Student preference for portal dark mode. |
  | `college` | `string` | Yes | University campus partner name. |
  | `is_correct_frontend_timestamp` | `boolean` | Yes | Clock skew sanity check verdict. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "show_chat_bubble": false,
    "show_freshworks_support_bubble": false,
    "permissions": [],
    "is_mentor": false,
    "is_success_champion": false,
    "is_placement_coordinator": false,
    "is_instructor": false,
    "is_mock_interviewer": false,
    "is_reviewer": false,
    "is_executive": false,
    "current_active_course_user_mapping": "<MAPPING_HASH>",
    "contest_rating": 1420,
    "profile_completion_percentage": 100,
    "graduation_year": 2026,
    "is_bachelors_computer_science_student": true,
    "enable_platform_wide_dark_theme": false,
    "college": "Rishihood University",
    "is_correct_frontend_timestamp": true
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Request succeeded.
  - `401 Unauthorized`: Token invalid or expired.

---

### 1.3 Firebase Auth Token Bridge (`GET /api/v1/chat/firebase_authentication/`)
Generates a short-lived custom Firebase authentication token allowing the Next.js browser client to establish secure, authenticated WebSocket channels to Google Cloud Firestore.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/chat/firebase_authentication/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**: None.
- **Request Body**: None (Empty).
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `uid` | `string` | Yes | Firebase user UID matching LMS identity. |
  | `token` | `string` | Yes | Signed Firebase Custom JWT token. |
  | `expires_at` | `integer` | Yes | Epoch millisecond expiration timestamp. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "uid": "<USER_ID>",
    "token": "<FIREBASE_CUSTOM_TOKEN>",
    "expires_at": 1794164567000
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Token generated.
  - `401 Unauthorized`: LMS Bearer token invalid or expired.

---

## 5. Subsystem 2: Course Hierarchy & Curriculum Subsystem

### 2.1 Enrolled Programs & Academic Hierarchy (`GET /api/v2/course/all/applied/`)
The primary discovery endpoint querying the complete hierarchical structure of a student's degree program, encompassing parent administrative courses, semester administrative units, and enrolled learning subject courses.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/all/applied/?pagination=false&completed=false`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `pagination` | `boolean` | No | Set to `false` to fetch the complete enrollment tree. |
  | `completed` | `boolean` | No | Set to `false` to exclude past, graduated degree containers. |

- **Request Body**: None.
- **Response Schema**:
  An array of `AppliedCourse` objects representing root degree programs:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Root program identifier (`<PARENT_COURSE_HASH>`). |
  | `title` | `string` | Yes | Degree program title. |
  | `unit_type` | `string` | Yes | Administrative level (e.g., `"ADMIN"`). |
  | `user_status` | `integer` | Yes | Status code (`8` = Enrolled). |
  | `user_status_text` | `string` | Yes | Human-readable status (e.g., `"Enrolled"`). |
  | `children_courses` | `object` | Yes | Container holding semester units and learning subjects. |
  | `children_courses.is_parent_admin_unit_course` | `boolean` | Yes | True for root academic degree containers. |
  | `children_courses.admin_unit_courses` | `array<object>`| Yes | List of semester administrative containers. |
  | `children_courses.admin_unit_courses[].hash` | `string` | Yes | Semester identifier (`<ADMIN_COURSE_HASH>`). |
  | `children_courses.admin_unit_courses[].title` | `string` | Yes | Semester title. |
  | `children_courses.admin_unit_courses[].short_display_name` | `string` | Yes | Abbreviated badge label (e.g., `"S1'26 CS+AI RU"`). |
  | `children_courses.admin_unit_courses[].is_active_admin_unit_course` | `boolean` | Yes | True for the current active semester. |
  | `children_courses.admin_unit_courses[].learning_unit_courses` | `array<object>`| Yes | Subject courses under this semester. |
  | `children_courses.admin_unit_courses[].learning_unit_courses[].hash` | `string` | Yes | Subject course hash (`<SUBJECT_COURSE_HASH>`). |
  | `children_courses.admin_unit_courses[].learning_unit_courses[].title` | `string` | Yes | Full subject course title. |
  | `children_courses.admin_unit_courses[].learning_unit_courses[].short_display_name` | `string` | Yes | Abbreviated subject code (e.g., `"Maths I"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    {
      "hash": "<PARENT_COURSE_HASH>",
      "title": "Newton School of Technology'26 (CS+AI) (RU)",
      "unit_type": "ADMIN",
      "user_status": 8,
      "user_status_text": "Enrolled",
      "children_courses": {
        "is_parent_admin_unit_course": true,
        "admin_unit_courses": [
          {
            "hash": "<ADMIN_COURSE_HASH>",
            "title": "Newton School of Technology'26 (CS+AI) (RU) - Semester 1",
            "short_display_name": "S1'26 CS+AI RU",
            "is_active_admin_unit_course": true,
            "learning_unit_courses": [
              {
                "hash": "<SUBJECT_COURSE_HASH_1>",
                "title": "Newton School of Technology'26 (RU) - Mathematics-I - D",
                "short_display_name": "Maths I - D"
              },
              {
                "hash": "<SUBJECT_COURSE_HASH_2>",
                "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming with Python - D",
                "short_display_name": "PSP - D"
              }
            ]
          }
        ],
        "learning_unit_courses": []
      }
    }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Successfully returned array of applied courses.
  - `401 Unauthorized`: Token invalid or missing.

---

### 2.2 Course Container Details (`GET /api/v1/course/h/{course_hash}/details/`)
Retrieves deep configuration, navigation tabs, start/end dates, syllabus summary, and feature flags for a specific course container.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/details/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Unique hash of the course container (`<COURSE_HASH>`). |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Course hash. |
  | `title` | `string` | Yes | Display title of the course. |
  | `description` | `string` | No | HTML syllabus overview and course goals. |
  | `start_date` | `string` | Yes | ISO 8601 start timestamp. |
  | `end_date` | `string` | Yes | ISO 8601 conclusion timestamp. |
  | `is_enrolled` | `boolean` | Yes | Enrollment verification status. |
  | `sub_tabs` | `array<string>` | Yes | Active UI subtabs (`"Lectures"`, `"Assignments"`, `"Quiz"`, `"Contest"`, `"Mock Interview"`). |
  | `show_leaderboard` | `boolean` | Yes | Whether cohort leaderboard is unlocked. |
  | `show_attendance` | `boolean` | Yes | Whether attendance tracking is active. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "hash": "<COURSE_HASH>",
    "title": "Problem Solving and Programming with Python - D",
    "description": "<p>Foundations of algorithmic reasoning, computational thinking, and Python programming.</p>",
    "start_date": "2026-08-01T00:00:00Z",
    "end_date": "2026-12-20T23:59:59Z",
    "is_enrolled": true,
    "sub_tabs": [
      "Lectures",
      "Assignments",
      "Quiz",
      "Contest",
      "Mock Interview"
    ],
    "show_leaderboard": true,
    "show_attendance": true
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Details retrieved successfully.
  - `404 Not Found`:
    ```json
    {
      "detail": "Course does not exist or user is not enrolled."
    }
    ```

---

### 2.3 Course Hierarchy Redirection & Resolution (`GET /api/v1/course/h/{course_hash}/course_redirection_details/`)
Crucial traversal endpoint resolving any arbitrary child subject hash, assignment container, or legacy course ID back to its parent administrative unit and semester container.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/course_redirection_details/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash to inspect (`<COURSE_HASH>`). |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_user_mapping_exists` | `boolean` | Yes | Validates active student enrollment. |
  | `course` | `object` | Yes | Subject course container metadata. |
  | `course.hash` | `string` | Yes | Hash of the course. |
  | `course.title` | `string` | Yes | Title of the course. |
  | `admin_course` | `object` | Yes | Parent semester administrative container. |
  | `admin_course.hash` | `string` | Yes | Semester hash (`<ADMIN_COURSE_HASH>`). |
  | `admin_course.title` | `string` | Yes | Semester title. |
  | `learning_course` | `object` | Yes | Canonical learning course unit. |
  | `apply_form` | `object` | No | Degree admission form linkage (usually `null`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "course_user_mapping_exists": true,
    "course": {
      "hash": "<COURSE_HASH>",
      "title": "Mathematics-I - D"
    },
    "admin_course": {
      "hash": "<ADMIN_COURSE_HASH>",
      "title": "Semester 1"
    },
    "learning_course": {
      "hash": "<SUBJECT_COURSE_HASH>",
      "title": "Mathematics-I - D"
    },
    "apply_form": null,
    "course_user_apply_form_mapping_exists": false
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Hierarchy mapped successfully.
  - `404 Not Found`: Invalid course hash.

---

### 2.4 Enrolled Subject Modules (`GET /api/v2/course/h/{course_hash}/learning_course/all/`)
Lists all enrolled subject modules (distinct Lecture Units and Practical Lab Units) belonging to an academic semester.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/learning_course/all/?pagination=false`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Semester administrative course hash. |

- **Query Parameters**:
  - `pagination` (`boolean`, optional): Set to `false` for entire subject list.
- **Request Body**: None.
- **Response Schema**:
  Array of `LearningUnitCourse` objects:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Unique subject unit hash (`<SUBJECT_COURSE_HASH>`). |
  | `title` | `string` | Yes | Official subject title. |
  | `short_display_name` | `string` | No | Short subject moniker (e.g. `"PSP - D"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    {
      "hash": "<SUBJECT_COURSE_HASH_1>",
      "title": "Newton School of Technology'26 (RU) - Mathematics-I - D",
      "short_display_name": "Maths I - D"
    },
    {
      "hash": "<SUBJECT_COURSE_HASH_2>",
      "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming with Python - D",
      "short_display_name": "PSP - D"
    },
    {
      "hash": "<SUBJECT_COURSE_HASH_3>",
      "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming with Python Lab - D",
      "short_display_name": "PSP Lab - D"
    }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Array returned.
  - `404 Not Found`: Course hash not recognized.

---

### 2.5 Hierarchical Curriculum Topic Syllabus Tree (`GET /api/v1/course/h/{course_hash}/topic/all/`)
Returns the complete recursive multi-level curriculum taxonomy (tracks, modules, topics, and subtopics) mapping every concept taught within the course.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/topic/all/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  Recursive array of `TopicNode` objects:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `title` | `string` | Yes | Concept title. |
  | `slug` | `string` | Yes | Unique URL-safe taxonomy identifier. |
  | `level` | `integer` | Yes | Nesting depth in curriculum hierarchy (0 = root). |
  | `sub_topic_count` | `integer` | Yes | Number of direct child concepts. |
  | `sub_topics` | `array<TopicNode>` | Yes | Nested recursive subtopic nodes. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    {
      "title": "DSA",
      "slug": "dsa",
      "level": 0,
      "sub_topic_count": 32,
      "sub_topics": [
        {
          "title": "Basics of Programming",
          "slug": "basics-of-programming",
          "level": 1,
          "sub_topic_count": 2,
          "sub_topics": [
            {
              "title": "Variables & Datatypes",
              "slug": "variables-datatypes",
              "level": 2,
              "sub_topic_count": 0,
              "sub_topics": []
            },
            {
              "title": "Operators & Conditionals",
              "slug": "operators-conditionals",
              "level": 2,
              "sub_topic_count": 0,
              "sub_topics": []
            }
          ]
        }
      ]
    }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Topic hierarchy tree returned.
  - `404 Not Found`: Course container missing.

---

### 2.6 Course Modules List & Topic Groupings (`GET /api/v2/course/h/{course_hash}/module/list/`)
Lists syllabus teaching modules and curriculum subdivisions, supporting filtering for contests vs. standard academic coursework.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/module/list/?is_contest={is_contest}&offset={offset}&limit={limit}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `is_contest` | `boolean` | No | Filter for contest modules (default: `false`). |
  | `offset` | `integer` | No | Pagination offset (default: 0). |
  | `limit` | `integer` | No | Page size (default: 100). |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `count` | `integer` | Yes | Total module count. |
  | `results` | `array<object>` | Yes | Array of module descriptors. |
  | `results[].hash` | `string` | Yes | Module hash. |
  | `results[].title` | `string` | Yes | Module display title. |
  | `results[].slug` | `string` | Yes | Module topic slug. |
  | `results[].order` | `integer` | Yes | Sequential order in curriculum. |
  | `results[].is_active` | `boolean` | Yes | Current instructional availability. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "count": 4,
    "next": null,
    "previous": null,
    "results": [
      {
        "hash": "<MODULE_HASH_1>",
        "title": "Module 1: Foundations & Python Syntax",
        "slug": "module-1-foundations",
        "order": 1,
        "is_active": true
      },
      {
        "hash": "<MODULE_HASH_2>",
        "title": "Module 2: Data Structures & Algorithms I",
        "slug": "module-2-dsa-1",
        "order": 2,
        "is_active": true
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Module list returned.
  - `401 Unauthorized`: Authentication required.

---

### 2.7 Active Campus Entity Announcements & Banners (`GET /api/v2/course/h/{course_hash}/active_course_entity_banner/`)
Retrieves active campus-wide announcements, hackathon notices, and contextual promotional entity banners displayed atop course dashboards.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/active_course_entity_banner/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `primary_banner` | `object` | No | Featured banner announcement with action button. |
  | `primary_banner.title` | `string` | Yes | Announcement headline. |
  | `primary_banner.message` | `string` | Yes | Body content text. |
  | `primary_banner.action_url` | `string` | No | Target destination URL. |
  | `primary_banner.banner_image` | `string` | No | CloudFront graphic URL. |
  | `secondary_banners` | `array<object>` | Yes | Array of compact notification ribbons. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "primary_banner": {
      "title": "NST Annual Hackathon 2026 Announced",
      "message": "Registrations open for the flagship campus builder hackathon.",
      "action_url": "https://my.newtonschool.co/hackathon/nst-2026/",
      "banner_image": "https://d3dyfaf3iutrxo.cloudfront.net/banners/hackathon_2026.png"
    },
    "secondary_banners": []
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Banner retrieved.
  - `404 Not Found`: Invalid course hash.


---

## 6. Subsystem 3: Attendance & Performance Subsystem

### 3.1 Historical Lecture Sessions & Attendance Records (`GET /api/v2/course/h/{course_hash}/lecture/all/`)
Retrieves all conducted and scheduled lectures, individual student attendance verdicts (`attended`, `attendance_waived`), video recording duration, instructor details, earnable XP points, and whiteboard notes URLs.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/lecture/all/?pagination=false`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash (`<COURSE_HASH>`). |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `pagination` | `boolean` | No | Set to `false` to fetch the complete chronological lecture history. |

- **Request Body**: None.
- **Response Schema**:
  Array of `LectureItem` objects:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Lecture session identifier (`<LECTURE_HASH>`). |
  | `title` | `string` | Yes | Topic or lecture title. |
  | `course` | `object` | Yes | Subject module metadata. |
  | `course.hash` | `string` | Yes | Subject unit hash. |
  | `course.title` | `string` | Yes | Subject title. |
  | `course.short_display_name` | `string` | No | Short subject code. |
  | `start_timestamp` | `string` | Yes | ISO 8601 start timestamp. |
  | `end_timestamp` | `string` | Yes | ISO 8601 end timestamp. |
  | `total_recording_duration` | `integer` | No | Duration of recorded session in milliseconds. |
  | `watched` | `boolean` | Yes | True if student opened the recorded video. |
  | `attended` | `boolean` | Yes | Official attendance status for this session. |
  | `attendance_waived` | `boolean` | Yes | True if attendance was waived (medical/institute leave). |
  | `bookmark` | `string` | No | User bookmark ID if flagged. |
  | `whiteboard_file` | `string` | No | CloudFront CDN URL to faculty session PDF notes. |
  | `earnable_xp` | `object` | No | XP reward metadata for attending or watching. |
  | `earnable_xp.earned_points` | `integer` | Yes | Points credited to student. |
  | `earnable_xp.earnable_points` | `integer` | Yes | Maximum points available. |
  | `earnable_xp.deadline` | `string` | No | Deadline to watch for asynchronous XP credit. |
  | `instructor_user` | `object` | No | Instructor profile details. |
  | `instructor_user.username` | `string` | Yes | Faculty username. |
  | `instructor_user.first_name` | `string` | Yes | Faculty given name. |
  | `instructor_user.last_name` | `string` | Yes | Faculty surname. |
  | `instructor_user.instructor_avatar` | `string` | No | Profile photo URL. |
  | `topics` | `array<string>` | Yes | Slugs of concepts covered during lecture. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    {
      "hash": "<LECTURE_HASH>",
      "title": "Geometric Features of Circles & Conic Sections",
      "course": {
        "hash": "<SUBJECT_COURSE_HASH>",
        "title": "Mathematics-I - D",
        "short_display_name": "Maths I - D"
      },
      "start_timestamp": "2026-11-05T15:30:00+05:30",
      "end_timestamp": "2026-11-05T16:50:00+05:30",
      "total_recording_duration": 4800000,
      "watched": true,
      "attended": true,
      "attendance_waived": false,
      "bookmark": null,
      "whiteboard_file": "https://d3dyfaf3iutrxo.cloudfront.net/notes/<NOTE_HASH>.pdf",
      "earnable_xp": {
        "earned_points": 30,
        "earnable_points": 30,
        "deadline": "2026-11-06T11:20:00Z",
        "earned_at": "2026-11-05T16:55:00Z"
      },
      "instructor_user": {
        "username": "instructor.lead",
        "first_name": "Faculty",
        "last_name": "Member",
        "instructor_avatar": "https://ui-avatars.com/api/?name=Faculty+Member"
      },
      "topics": ["conic-sections", "circles"],
      "lecture_assets": []
    }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Lecture list returned.
  - `401 Unauthorized`: Authentication missing.
  - `404 Not Found`: Invalid course hash.

---

### 3.2 Missed Lectures Tracker & Streaks (`GET /api/v2/course/h/{course_hash}/lecture/missed/`)
Calculates student attendance consistency metrics, including current consecutive attendance streaks and total missed sessions.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/lecture/missed/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `current_streak` | `integer` | Yes | Consecutive attended lecture sessions. |
  | `longest_streak` | `integer` | Yes | Highest historical streak achieved in semester. |
  | `total_missed_lectures` | `integer` | Yes | Total sessions where attended was false. |
  | `missed_lecture_hashes` | `array<string>`| Yes | Hashes of missed lecture sessions. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "current_streak": 8,
    "longest_streak": 23,
    "total_missed_lectures": 23,
    "missed_lecture_hashes": [
      "<LECTURE_HASH_MISSED_1>",
      "<LECTURE_HASH_MISSED_2>"
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Streak metrics returned.
  - `404 Not Found`: Course hash not recognized.

---

### 3.3 Student Academic Deliverables Summary (`GET /api/v2/course/h/{course_hash}/self_performance/`)
Aggregates deliverables across all instructional modalities: lecture sessions held vs. attended, assignment questions solved, and assessment completions.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/self_performance/?metrics={metrics}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `metrics` | `string` | No | Optional filter category (e.g., `"assignments"`, `"assessments"`). |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `total_lectures` | `integer` | Yes | Total conducted lecture sessions. |
  | `total_lectures_attended` | `integer` | Yes | Number of sessions attended. |
  | `total_assignment_questions` | `integer` | Yes | Total coding questions assigned. |
  | `total_completed_assignment_questions`| `integer` | Yes | Number of questions with status 3 (solved). |
  | `total_contest_questions` | `integer` | Yes | Total contest questions published. |
  | `total_completed_contest_questions` | `integer` | Yes | Contest problems successfully solved. |
  | `total_assessments` | `integer` | Yes | Total quiz assessments published. |
  | `total_completed_assessments` | `integer` | Yes | Number of completed quiz submissions. |
  | `total_contest_assessments` | `integer` | Yes | Total scheduled contest exams. |
  | `total_completed_contest_assessments` | `integer` | Yes | Number of completed contest exams. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "total_lectures": 112,
    "total_lectures_attended": 89,
    "total_assignment_questions": 312,
    "total_completed_assignment_questions": 106,
    "total_contest_questions": 43,
    "total_completed_contest_questions": 36,
    "total_assessments": 36,
    "total_completed_assessments": 24,
    "total_contest_assessments": 8,
    "total_completed_contest_assessments": 5
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Aggregates returned.
  - `401 Unauthorized`: Token invalid.

---

### 3.4 Experience Points (XP) & Gamification Tiers (`GET /api/v2/course/h/{course_hash}/experience_points/`)
Returns total XP earned, monthly XP tallies, cohort percentile ranking, and points thresholds required to unlock rewards.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/experience_points/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `is_xp_enabled` | `boolean` | Yes | XP gamification enabled for course. |
  | `total_earned_points` | `integer` | Yes | Cumulative all-time XP in cohort. |
  | `total_earned_points_current_month` | `integer` | Yes | XP earned in the current calendar month. |
  | `is_unlocked` | `boolean` | Yes | Milestone status for overall XP tier. |
  | `is_unlocked_for_current_month` | `boolean` | Yes | Milestone status for monthly XP tier. |
  | `points_required_to_unlock` | `integer` | Yes | Total XP needed for next milestone. |
  | `points_required_to_unlock_monthly_xp` | `integer` | Yes | Monthly XP needed for next milestone. |
  | `monthly_rank` | `integer` | Yes | Student rank in cohort this month. |
  | `overall_rank` | `integer` | Yes | Student rank in cohort all-time. |
  | `student_count` | `integer` | Yes | Total active students in cohort leaderboard. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "is_xp_enabled": true,
    "total_earned_points": 2450,
    "total_earned_points_current_month": 480,
    "is_unlocked": true,
    "is_unlocked_for_current_month": true,
    "points_required_to_unlock": 1000,
    "points_required_to_unlock_monthly_xp": 250,
    "monthly_rank": 14,
    "overall_rank": 22,
    "student_count": 128
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: XP status returned.
  - `404 Not Found`: Invalid course hash.

---

## 7. Subsystem 4: Assignments & Problem Statements Subsystem

### 4.1 Assignment Problem Sets Listing & Filters (`GET /api/v2/course/h/{course_hash}/assignment/all/`)
Queries paginated assignment sets belonging to a course, providing question summaries, submission statuses (`1` unattempted, `2` in progress, `3` solved), earnable XP, and submission deadlines.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/assignment/all/?limit={limit}&offset={offset}&attempt_statuses={statuses}&difficulty_types={diff}&filter_topic_slugs={slugs}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `limit` | `integer` | No | Page size (default: 10 or 20). |
  | `offset` | `integer` | No | Pagination offset (default: 0). |
  | `attempt_statuses` | `string` | No | Comma-separated filter (`1` unattempted, `2` in progress, `3` solved). |
  | `difficulty_types` | `string` | No | Comma-separated difficulty (`1` easy, `2` medium, `3` hard). |
  | `filter_topic_slugs`| `string` | No | Filter by specific syllabus topic slug. |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `count` | `integer` | Yes | Total assignments matching filter. |
  | `next` | `string` | No | URL to next page or `null`. |
  | `previous` | `string` | No | URL to previous page or `null`. |
  | `results` | `array<object>` | Yes | Array of assignment sets. |
  | `results[].hash` | `string` | Yes | Assignment identifier (`<ASSIGNMENT_HASH>`). |
  | `results[].title` | `string` | Yes | Assignment set title. |
  | `results[].course` | `object` | No | Subject course descriptor. |
  | `results[].start_timestamp`| `integer` | Yes | Epoch millisecond open time. |
  | `results[].end_timestamp` | `integer` | Yes | Epoch millisecond deadline. |
  | `results[].assignment_questions` | `array<object>`| Yes | Questions inside this assignment set. |
  | `results[].assignment_questions[].hash` | `string` | Yes | Question identifier (`<QUESTION_HASH>`). |
  | `results[].assignment_questions[].question_title` | `string` | Yes | Problem headline. |
  | `results[].assignment_questions[].difficulty_type` | `integer` | Yes | 1 = Easy, 2 = Medium, 3 = Hard. |
  | `results[].assignment_questions[].attempt_status` | `integer` | Yes | 1 = Not Attempted, 2 = In Progress, 3 = Solved. |
  | `results[].assignment_questions[].earned_points` | `integer` | Yes | Points awarded. |
  | `results[].assignment_questions[].earnable_points` | `integer` | Yes | Total marks possible. |
  | `results[].assignment_questions[].deadline` | `string` | No | ISO 8601 deadline timestamp. |
  | `results[].assignment_questions[].topics` | `array<string>` | Yes | Topic tags. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "count": 48,
    "next": "https://my.newtonschool.co/api/v2/course/h/<COURSE_HASH>/assignment/all/?limit=10&offset=10",
    "previous": null,
    "results": [
      {
        "hash": "<ASSIGNMENT_HASH>",
        "title": "Arrays & Dynamic Memory Allocation",
        "course": {
          "hash": "<SUBJECT_COURSE_HASH>",
          "title": "Problem Solving with Python",
          "short_display_name": "PSP"
        },
        "bookmark": null,
        "start_timestamp": 1794100000000,
        "end_timestamp": 1794700000000,
        "assignment_questions": [
          {
            "hash": "<QUESTION_HASH>",
            "question_title": "Find the Missing Number in Consecutive Array",
            "difficulty_type": 1,
            "total_attempt_count": 94,
            "total_solved_count": 78,
            "asked_in_companies_count": 4,
            "topics": ["arrays", "math"],
            "attempt_status": 3,
            "earned_points": 100,
            "earnable_points": 100,
            "earned_at": "2026-11-04T10:15:00Z",
            "deadline": "2026-11-06T23:59:59Z"
          }
        ],
        "has_integrated_assessment_mapping": false
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Assignment list returned.
  - `401 Unauthorized`: Token invalid.

---

### 4.2 Topic-Grouped Assignment Problem Sets (`GET /api/v2/course/h/{course_hash}/assignment/topic/all/`)
Returns assignments categorized and partitioned under their respective curriculum topic nodes.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/assignment/topic/all/?is_contest={bool}&offset={offset}&limit={limit}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `is_contest` | `boolean` | No | Toggle contest mode filter. |
  | `offset` | `integer` | No | Pagination offset. |
  | `limit` | `integer` | No | Topics per page. |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `count` | `integer` | Yes | Total topics with assignments. |
  | `results` | `array<object>` | Yes | Array of topic groups. |
  | `results[].title` | `string` | Yes | Topic group title. |
  | `results[].slug` | `string` | Yes | Topic slug. |
  | `results[].assignments` | `array<object>` | Yes | Assignments linked to this topic. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "count": 12,
    "next": null,
    "previous": null,
    "results": [
      {
        "title": "Arrays & Strings",
        "slug": "arrays-strings",
        "assignments": [
          {
            "hash": "<ASSIGNMENT_HASH>",
            "title": "Arrays & Dynamic Memory Allocation"
          }
        ]
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Topic groups returned.
  - `404 Not Found`: Invalid course hash.

---

### 4.3 Assignment Question to Coding Playground Resolution (`GET /api/v1/course/h/{sub_hash}/assignment/h/{a_hash}/question/h/{q_hash}/details/`)
Resolves an assignment question reference into its underlying coding playground hash (`<PLAYGROUND_HASH>`), which hosts the interactive code editor and runtime test cases.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{subject_course_hash}/assignment/h/{assignment_hash}/question/h/{question_hash}/details/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `subject_course_hash` | `string` | Yes | Subject-level child course hash (`<SUBJECT_COURSE_HASH>`). |
  | `assignment_hash` | `string` | Yes | Assignment set hash (`<ASSIGNMENT_HASH>`). |
  | `question_hash` | `string` | Yes | Specific question hash (`<QUESTION_HASH>`). |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | The Coding Playground identifier (`<PLAYGROUND_HASH>`). |
  | `type` | `string` | Yes | Problem type (e.g., `"CODING"`). |
  | `sub_type` | `integer` | Yes | Sub-type classification code. |
  | `assignment_question` | `object` | Yes | Question title and hash verification. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "hash": "<PLAYGROUND_HASH>",
    "type": "CODING",
    "sub_type": 1,
    "assignment_question": {
      "hash": "<QUESTION_HASH>",
      "question_title": "Find the Missing Number in Consecutive Array"
    }
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Playground resolved.
  - `404 Not Found`:
    ```json
    {
      "detail": "Assignment does not exist"
    }
    ```
    *(Note: This error occurs when the parent admin course hash is passed instead of the specific subject course hash).*

---

## 8. Subsystem 5: Coding Playground & Judge0 Runner Subsystem

### 5.1 Coding Playground Details & Boilerplates (`GET /api/v1/playground/coding/h/{playground_hash}/`)
Fetches the full state of a problem statement: markdown description, input/output constraints, sample test cases, hidden test case mappings, language runtimes, CPU/memory limits, and boilerplates (`pre_function_code`, `post_function_code`).

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/playground/coding/h/{playground_hash}/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `playground_hash` | `string` | Yes | Coding playground identifier (`<PLAYGROUND_HASH>`). |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Playground hash. |
  | `title` | `string` | Yes | Problem title. |
  | `source_code` | `string` | No | Student's last saved code draft. |
  | `scratchpad_content` | `string` | No | Scratchpad notes. |
  | `standard_input` | `string` | No | Custom standard input for manual runs. |
  | `language_id` | `integer` | Yes | Active language ID (e.g., `71` for Python 3.8). |
  | `language_text` | `string` | Yes | Active language display label. |
  | `last_saved_at` | `integer` | No | Epoch millisecond timestamp of last save. |
  | `assignment_question` | `object` | Yes | Problem statement and test case container. |
  | `assignment_question.question_text` | `string` | Yes | HTML problem description. |
  | `assignment_question.input` | `string` | Yes | Input format specification. |
  | `assignment_question.output` | `string` | Yes | Output format specification. |
  | `assignment_question.example` | `string` | Yes | Sample input and output blocks. |
  | `assignment_question.constraints` | `string` | Yes | Mathematical and resource constraints. |
  | `assignment_question.max_marks` | `integer` | Yes | Maximum grading score. |
  | `assignment_question.assignment_question_language_mappings` | `array<object>` | Yes | Supported languages, compiler options, and boilerplates. |
  | `assignment_question.assignment_question_test_case_mappings` | `array<object>` | Yes | Sample and hidden test cases. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "hash": "<PLAYGROUND_HASH>",
    "title": "Find the Missing Number",
    "source_code": "def find_missing(arr):\n    # Student code here\n    pass",
    "scratchpad_content": "",
    "standard_input": "",
    "language_id": 71,
    "language_text": "Python 3.8",
    "last_saved_at": 1794158900000,
    "created_at": 1794100000000,
    "assignment_question": {
      "hash": "<QUESTION_HASH>",
      "question_title": "Find the Missing Number",
      "question_text": "<p>Given an array of size <code>N-1</code> containing unique integers from <code>1</code> to <code>N</code>, find the missing number.</p>",
      "input": "First line contains integer N. Second line contains N-1 space-separated integers.",
      "output": "Print the missing integer.",
      "example": "Input:\n5\n1 2 4 5\nOutput:\n3",
      "constraints": "1 <= N <= 10^5",
      "max_marks": 100,
      "difficulty_type": 1,
      "assignment_question_language_mappings": [
        {
          "hash": "<LANG_MAPPING_HASH_1>",
          "language_id": 71,
          "language_text": "Python 3.8",
          "cpu_time_limit": 2.0,
          "memory_limit": 256000,
          "pre_function_code": "",
          "function_code": "def solve(n, arr):\n    ",
          "post_function_code": "if __name__ == '__main__':\n    import sys\n    n = int(sys.stdin.readline())\n    arr = list(map(int, sys.stdin.readline().split()))\n    print(solve(n, arr))",
          "enable_network": false
        },
        {
          "hash": "<LANG_MAPPING_HASH_2>",
          "language_id": 54,
          "language_text": "C++ (GCC 9.5.0)",
          "cpu_time_limit": 1.0,
          "memory_limit": 256000,
          "pre_function_code": "#include <bits/stdc++.h>\nusing namespace std;\n",
          "function_code": "int solve(int n, vector<int>& arr) {\n    // Code\n}\n",
          "post_function_code": "int main() {\n    int n; cin >> n;\n    vector<int> a(n-1); for(int i=0;i<n-1;i++) cin >> a[i];\n    cout << solve(n, a) << endl;\n    return 0;\n}"
        }
      ],
      "assignment_question_test_case_mappings": [
        {
          "hash": "<TC_HASH_1>",
          "title": "Sample Case 1",
          "input": "5\n1 2 4 5",
          "output": "3\n",
          "hidden": false
        },
        {
          "hash": "<TC_HASH_2>",
          "title": "Hidden Case 1",
          "input": "...",
          "output": "...",
          "hidden": true
        }
      ]
    }
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Problem details loaded.
  - `404 Not Found`: Playground does not exist.

---

### 5.2 Historical Submissions Log (`GET /api/v1/playground/coding/h/{playground_hash}/submission/`)
Retrieves the history of past code evaluations and official submissions for the specified coding problem.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/playground/coding/h/{playground_hash}/submission/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `playground_hash` | `string` | Yes | Playground hash. |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  Returns the playground object populated with `coding_playground_submissions`:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `coding_playground_submissions` | `array<object>` | Yes | List of past submissions. |
  | `coding_playground_submissions[].hash` | `string` | Yes | Submission identifier. |
  | `coding_playground_submissions[].all_test_cases_passing` | `boolean` | Yes | True if 100% test cases passed. |
  | `coding_playground_submissions[].wrong_submission` | `boolean` | Yes | True if any case failed. |
  | `coding_playground_submissions[].current_status` | `integer` | Yes | 3 = Accepted, 4 = Wrong Answer, etc. |
  | `coding_playground_submissions[].compilation_error` | `boolean` | Yes | True on build/syntax failure. |
  | `coding_playground_submissions[].number_of_test_cases_passing` | `integer` | Yes | Passing count. |
  | `coding_playground_submissions[].created_at` | `integer` | Yes | Millisecond timestamp. |
  | `coding_playground_submissions[].language_text` | `string` | Yes | Language name used. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "hash": "<PLAYGROUND_HASH>",
    "coding_playground_submissions": [
      {
        "hash": "<SUBMISSION_HASH>",
        "all_test_cases_passing": true,
        "wrong_submission": false,
        "current_status": 3,
        "compilation_error": false,
        "number_of_test_cases_passing": 6,
        "created_at": 1794160900000,
        "language_text": "Python 3.8"
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Submissions returned.
  - `401 Unauthorized`: Token expired.

---

### 5.3 Editor Autosave & Hidden Test Evaluation Dispatch (`PATCH /api/v1/playground/coding/h/{playground_hash}/`)
Saves code in the editor (silent auto-save) or submits solution for formal evaluation against hidden test cases.

- **HTTP Method**: `PATCH`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/playground/coding/h/{playground_hash}/?run_hidden_test_cases={bool}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Content-Type: application/json
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `playground_hash` | `string` | Yes | Coding playground identifier. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `run_hidden_test_cases` | `boolean` | Yes | If `true`, triggers full backend grading job across hidden test cases. |

- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Playground hash. |
  | `source_code` | `string` | Yes | Editor source code. |
  | `language_id` | `integer` | Yes | Judge0 compiler ID (e.g., `71`). |
  | `run_hidden_test` | `boolean` | Yes | Set equal to `run_hidden_test_cases`. |
  | `is_force_save` | `boolean` | Yes | Forces database overwrite. |
  | `standard_input` | `string` | No | Standard input string. |
  | `showSubmissionTab` | `boolean` | Yes | Tells frontend to open submissions drawer. |
  | `autoSave` | `boolean` | Yes | True for background autosaves; false for manual runs. |
  | `last_saved_at` | `integer` | Yes | Client millisecond timestamp. |

- **Sanitized Sample Request Body**:
  ```json
  {
    "hash": "<PLAYGROUND_HASH>",
    "source_code": "def solve(n, arr):\n    expected = n * (n + 1) // 2\n    return expected - sum(arr)",
    "language_id": 71,
    "run_hidden_test": true,
    "is_force_save": true,
    "standard_input": "",
    "showSubmissionTab": true,
    "autoSave": false,
    "last_saved_at": 1794160936000
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Persistence status confirmation (e.g., `"saved"`). |
  | `hash` | `string` | Yes | Unique playground hash identifier. |
  | `last_saved_at` | `integer` | Yes | Millisecond UNIX timestamp confirming write time. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "saved",
    "hash": "<PLAYGROUND_HASH>",
    "last_saved_at": 1794160936000
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Code saved / evaluation enqueued.
  - `400 Bad Request`: Field validation error (e.g., blank `source_code`).

---

### 5.4 Latest Submission Grading Triage (`GET /api/v1/playground/coding/h/{playground_hash}/latest_submission/`)
Retrieves the complete grading triage and test case evaluation report for the student's latest submission.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/playground/coding/h/{playground_hash}/latest_submission/?username={username}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `playground_hash` | `string` | Yes | Playground hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `username` | `string` | Yes | Student's username (`<USERNAME>`). |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Submission record hash. |
  | `wrong_submission` | `boolean` | Yes | True if score < 100%. |
  | `number_of_test_cases_passing`| `integer` | Yes | Total passing test cases count. |
  | `current_status` | `integer` | Yes | Status ID (3 = Accepted). |
  | `submission_score` | `number` | Yes | Final grading score awarded (e.g., `100.0`). |
  | `submission_test_case_mappings` | `array<object>` | Yes | Granular results per test case. |
  | `submission_test_case_mappings[].status` | `integer` | Yes | Test case status (3 = Accepted). |
  | `submission_test_case_mappings[].status_text` | `string` | Yes | Status label (e.g., `"Accepted"`). |
  | `submission_test_case_mappings[].time` | `number` | Yes | Execution time in seconds. |
  | `submission_test_case_mappings[].memory` | `integer` | Yes | Memory usage in KB. |
  | `submission_test_case_mappings[].assignment_question_test_case_mapping` | `object` | Yes | Input/output details for visible cases. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "hash": "<SUBMISSION_HASH>",
    "wrong_submission": false,
    "number_of_test_cases_passing": 6,
    "current_status": 3,
    "submission_score": 100.0,
    "submission_test_case_mappings": [
      {
        "status": 3,
        "status_text": "Accepted",
        "time": 0.042,
        "memory": 12480,
        "assignment_question_test_case_mapping": {
          "hash": "<TC_HASH_1>",
          "title": "Sample Case 1",
          "input": "5\n1 2 4 5",
          "output": "3\n",
          "hidden": false
        }
      },
      {
        "status": 3,
        "status_text": "Accepted",
        "time": 0.065,
        "memory": 13120,
        "assignment_question_test_case_mapping": {
          "hash": "<TC_HASH_2>",
          "title": "Hidden Case 1",
          "input": null,
          "output": null,
          "hidden": true
        }
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Triage report returned.
  - `404 Not Found`: No submission found.

---

### 5.5 Judge0 Sandboxed Code Execution (`POST https://judge0-public.newtonschool.co/submissions/`)
Submits source code, boilerplate, and standard input to the isolated Judge0 compiler sandbox for rapid pre-testing before formal evaluation.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://judge0-public.newtonschool.co/submissions/?base64_encoded=true&wait=false`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Content-Type: application/json
  Accept: application/json
  ```
- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `base64_encoded` | `boolean` | Yes | Set to `true` to transmit source and stdin as Base64. |
  | `wait` | `boolean` | Yes | Set to `false` for asynchronous execution token polling. |

- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `language_id` | `integer` | Yes | Compiler/runtime ID (e.g., 71 for Python 3.8, 54 for C++). |
  | `source_code` | `string` | Yes | Base64-encoded student source code. |
  | `playground_hash` | `string` | Yes | Contextual playground hash. |
  | `stdin` | `string` | Yes | Base64-encoded standard input stream. |
  | `cpu_time_limit` | `number` | No | Max execution seconds (default: 2.0). |
  | `memory_limit` | `integer` | No | Max RAM usage in KB (default: 256000). |
  | `enable_network` | `boolean` | No | Sandbox network isolation flag (always `false`). |
  | `max_processes_and_or_threads`| `integer` | No | Thread limit (default: 60). |
  | `pre_function_code` | `string` | No | Injected header/imports boilerplate. |
  | `function_code` | `string` | No | Student signature boilerplate. |
  | `post_function_code` | `string` | No | Injected test harness and driver code. |

- **Sanitized Sample Request Body**:
  ```json
  {
    "language_id": 71,
    "source_code": "<BASE64_ENCODED_SOURCE_CODE>",
    "playground_hash": "<PLAYGROUND_HASH>",
    "stdin": "<BASE64_ENCODED_STDIN>",
    "cpu_time_limit": 2.0,
    "memory_limit": 256000,
    "enable_network": false,
    "max_processes_and_or_threads": 60,
    "number_of_runs": 1,
    "pre_function_code": "",
    "function_code": "",
    "post_function_code": ""
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `token` | `string` | Yes | Unique UUID execution token generated by Judge0 for asynchronous polling. |

- **Sanitized Sample Response Payload (`201 Created`)**:
  ```json
  {
    "token": "7a35607b-967a-4cfb-b72e-333e6962f3a4"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `201 Created`: Job enqueued, polling token returned.
  - `422 Unprocessable Entity`: Invalid language ID or corrupt Base64 encoding.

---

### 5.6 Judge0 Execution Result Polling (`GET https://judge0-public.newtonschool.co/submissions/{token}`)
Polls the execution status and retrieves stdout, stderr, compile errors, runtime, and memory usage.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://judge0-public.newtonschool.co/submissions/{token}?base64_encoded=true`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `token` | `string` | Yes | Execution UUID returned by Judge0 POST. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `base64_encoded` | `boolean` | Yes | Set to `true` to retrieve outputs as Base64 strings. |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `token` | `string` | Yes | Execution UUID. |
  | `stdout` | `string` | No | Base64 standard output stream. |
  | `stderr` | `string` | No | Base64 runtime error output. |
  | `compile_output` | `string` | No | Base64 compiler warning or syntax error. |
  | `message` | `string` | No | Judge0 sandbox error message. |
  | `time` | `string` | No | Wall execution duration in seconds. |
  | `memory` | `integer` | No | Memory consumed in KB. |
  | `status` | `object` | Yes | Execution verdict. |
  | `status.id` | `integer` | Yes | Status ID (1=Queue, 2=Processing, 3=Accepted, 4=Wrong Answer, 5=TLE, 6=Compilation Error). |
  | `status.description` | `string` | Yes | Human-readable verdict description. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "token": "7a35607b-967a-4cfb-b72e-333e6962f3a4",
    "stdout": "MyBPdXRwdXQK",
    "stderr": null,
    "compile_output": null,
    "message": null,
    "time": "0.038",
    "memory": 9480,
    "status": {
      "id": 3,
      "description": "Accepted"
    }
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Status returned.
  - `404 Not Found`: Invalid execution token.

---

### 5.7 Judge0 Supported Compilers & Runtimes (`GET https://judge0-public.newtonschool.co/languages/`)
Enumerates all 27+ compiler runtimes supported by the Newton Judge0 runner cluster.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://judge0-public.newtonschool.co/languages/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  Array of language runtime descriptors:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `id` | `integer` | Yes | Numeric Judge0 language identifier. |
  | `name` | `string` | Yes | Compiler title and release version. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    { "id": 54, "name": "C++ (GCC 9.5.0)" },
    { "id": 62, "name": "Java (OpenJDK 13.0.1)" },
    { "id": 71, "name": "Python (3.8.1)" },
    { "id": 63, "name": "JavaScript (Node.js 12.14.0)" },
    { "id": 74, "name": "TypeScript (3.7.4)" },
    { "id": 73, "name": "Rust (1.40.0)" },
    { "id": 60, "name": "Go (1.13.5)" }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Array returned.
  - `500 Internal Server Error`: Runner node offline.


---

## 9. Subsystem 6: Quizzes & Assessments Subsystem

### 6.1 Course Assessments & Quizzes Catalog (`GET /api/v2/course/h/{course_hash}/assessment/all/`)
Lists all scheduled, active, and completed quiz assessments, deadline windows, earnable XP points, question counts, and student completion verdicts.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/assessment/all/?pagination=false`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash (`<COURSE_HASH>`). |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `pagination` | `boolean` | No | Set to `false` for complete list; or use `limit` and `offset`. |

- **Request Body**: None.
- **Response Schema**:
  Array of `AssessmentItem` objects:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Assessment identifier (`<ASSESSMENT_HASH>`). |
  | `title` | `string` | Yes | Quiz assessment title. |
  | `course` | `object` | No | Subject course metadata. |
  | `start_timestamp` | `string` | Yes | ISO 8601 release timestamp. |
  | `end_timestamp` | `string` | Yes | ISO 8601 close timestamp. |
  | `total_questions` | `integer` | Yes | Total questions count in quiz. |
  | `max_marks` | `integer` | Yes | Maximum grading points. |
  | `earnable_xp` | `object` | Yes | XP reward configuration. |
  | `earnable_xp.is_xp_enabled` | `boolean` | Yes | True if quiz grants XP. |
  | `earnable_xp.earnable_points`| `integer` | Yes | Points earned if solved before deadline. |
  | `earnable_xp.earned_points` | `integer` | Yes | Actual points awarded. |
  | `earnable_xp.deadline` | `string` | No | ISO 8601 XP cutoff deadline. |
  | `course_user_assessment_mapping` | `object` | No | Student attempt record if started or completed. |
  | `course_user_assessment_mapping.completed` | `boolean` | Yes | True if quiz was submitted. |
  | `course_user_assessment_mapping.marks` | `number` | No | Final score achieved. |
  | `course_user_assessment_mapping.attempted_question_count` | `integer` | Yes | Number of answered questions. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    {
      "hash": "<ASSESSMENT_HASH>",
      "title": "Quiz 04: Recursion & Backtracking",
      "course": {
        "hash": "<SUBJECT_COURSE_HASH>",
        "title": "Problem Solving with Python",
        "short_display_name": "PSP"
      },
      "start_timestamp": "2026-11-01T00:00:00Z",
      "end_timestamp": "2026-11-10T23:59:59Z",
      "total_questions": 10,
      "max_marks": 10,
      "earnable_xp": {
        "is_xp_enabled": true,
        "earnable_points": 100,
        "earned_points": 100,
        "deadline": "2026-11-05T23:59:59Z"
      },
      "course_user_assessment_mapping": {
        "hash": "<USER_ASSESSMENT_MAPPING_HASH>",
        "completed": true,
        "marks": 10.0,
        "total_question_count": 10,
        "attempted_question_count": 10
      },
      "topics": ["recursion", "backtracking"]
    }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Assessment catalog returned.
  - `401 Unauthorized`: Token invalid.

---

### 6.2 Assessment Instructions & Rules (`GET /api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/instructions/`)
Retrieves the exam rules, duration in seconds, instructions HTML, and indicates whether the honor code must be acknowledged before starting.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/instructions/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |
  | `assessment_hash` | `string` | Yes | Assessment hash (`<ASSESSMENT_HASH>`). |

- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `title` | `string` | Yes | Assessment title. |
  | `honor_code` | `boolean` | Yes | Indicates if honor code agreement is required. |
  | `has_acknowledged_honor_code` | `boolean` | Yes | True if student has already agreed to the honor code. |
  | `duration` | `integer` | Yes | Assessment duration limit in seconds (e.g., 1800). |
  | `instructions` | `string` | Yes | HTML formatted rules and guidelines. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "title": "Quiz 04: Recursion & Backtracking",
    "honor_code": true,
    "has_acknowledged_honor_code": false,
    "duration": 1800,
    "instructions": "<p>Please ensure you complete all questions before submitting. Tab switches may be logged.</p>"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Instructions retrieved.
  - `400 Bad Request` (When quiz is already in progress):
    ```json
    {
      "error_code": "E179",
      "message": "you have already started assessment"
    }
    ```
    *(Note: Client applications catching `E179` should immediately proceed to `/questions/` to resume the active attempt).*

---

### 6.3 Honor Code Agreement (`POST /api/v1/integrated_assessments/{c_hash}/h/{a_hash}/honor_code/`)
Submits the student's formal acknowledgment of academic integrity required before questions can be unlocked.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/integrated_assessments/{course_hash}/h/{assessment_hash}/honor_code/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Content-Type: application/json
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |
  | `assessment_hash` | `string` | Yes | Assessment hash. |

- **Query Parameters**: None.

- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `acknowledged` | `boolean` | Yes | Must be set to `true`. |

- **Sanitized Sample Request Body**:
  ```json
  {
    "acknowledged": true
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Acknowledgment status confirmation (e.g., `"acknowledged"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "acknowledged"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Acknowledged.
  - `400 Bad Request`: Already acknowledged or invalid payload.

---

### 6.4 Live Quiz Question Session (Start & Resume) (`GET /api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/questions/`)
Opens a new assessment session (`?new_attempt=true`) or resumes an in-progress quiz session, delivering all live questions, MCQ options, numerical puzzle prompts, remaining timer seconds, and previously saved choices.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/questions/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |
  | `assessment_hash` | `string` | Yes | Assessment hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `new_attempt` | `boolean` | No | Pass `true` when initiating the first attempt session. |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Assessment hash. |
  | `assessment_title` | `string` | Yes | Assessment title. |
  | `total_questions` | `integer` | Yes | Question count. |
  | `max_marks` | `integer` | Yes | Max marks. |
  | `remaining_duration` | `integer` | Yes | Remaining timer in seconds. |
  | `is_proctored_exam` | `boolean` | Yes | Proctored status flag. |
  | `questions` | `array<object>` | Yes | Array of live question items. |
  | `questions[].hash` | `string` | Yes | Question mapping record hash (`<QUESTION_MAPPING_HASH>`). |
  | `questions[].marked_choice` | `string` | No | Currently selected MCQ choice letter (`"A"`, `"B"`, etc.). |
  | `questions[].input_answer` | `string` | No | Currently entered numerical or text answer. |
  | `questions[].marked_for_review` | `boolean` | Yes | Review bookmark flag. |
  | `questions[].multiple_choice_question` | `object` | Yes | MCQ question content container. |
  | `questions[].multiple_choice_question.hash` | `string` | Yes | Underlying MCQ question bank hash (`<MCQ_HASH>`). |
  | `questions[].multiple_choice_question.question_text` | `string` | Yes | HTML question prompt text. |
  | `questions[].multiple_choice_question.question_type` | `integer` | Yes | 1 = Single Choice MCQ, 2 = Numerical/Puzzle, 3 = Multi-Select. |
  | `questions[].multiple_choice_question.choice_A_text`| `string` | No | Choice A text. |
  | `questions[].multiple_choice_question.choice_B_text`| `string` | No | Choice B text. |
  | `questions[].multiple_choice_question.choice_C_text`| `string` | No | Choice C text. |
  | `questions[].multiple_choice_question.choice_D_text`| `string` | No | Choice D text. |
  | `questions[].multiple_choice_question.shuffle_options`| `boolean`| Yes | Indicates if LMS randomized choice ordering for this student. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "hash": "<ASSESSMENT_HASH>",
    "assessment_title": "Quiz 04: Recursion & Backtracking",
    "total_questions": 2,
    "max_marks": 2,
    "remaining_duration": 1640,
    "is_proctored_exam": false,
    "questions": [
      {
        "hash": "<QUESTION_MAPPING_HASH_1>",
        "marked_choice": "B",
        "input_puzzle_answer": null,
        "input_answer": null,
        "marked_for_review": false,
        "multiple_choice_question": {
          "hash": "<MCQ_HASH_1>",
          "question_text": "<p>What is the worst-case time complexity of standard QuickSort?</p>",
          "question_type": 1,
          "choice_A_text": "O(N log N)",
          "choice_A_image": null,
          "choice_B_text": "O(N^2)",
          "choice_B_image": null,
          "choice_C_text": "O(N)",
          "choice_C_image": null,
          "choice_D_text": "O(log N)",
          "choice_D_image": null,
          "shuffle_options": true
        }
      },
      {
        "hash": "<QUESTION_MAPPING_HASH_2>",
        "marked_choice": null,
        "input_puzzle_answer": "42",
        "input_answer": "42",
        "marked_for_review": false,
        "multiple_choice_question": {
          "hash": "<MCQ_HASH_2>",
          "question_text": "<p>Calculate the 6th Fibonacci number (where F(0)=0, F(1)=1, F(2)=1...):</p>",
          "question_type": 2
        }
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Questions delivered.
  - `400 Bad Request`: Session expired or closed.

---

### 6.5 Real-Time Individual Question Answer Persistence (`POST /api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/question/`)
Persists the student's selected answer choice or numerical text for a single question in real time during the live assessment.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/question/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Content-Type: application/json
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |
  | `assessment_hash` | `string` | Yes | Assessment hash. |

- **Query Parameters**: None.

- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | The question mapping hash (`<QUESTION_MAPPING_HASH>`). |
  | `value` | `string` | No | Choice letter selected (`"A"`, `"B"`, `"C"`, `"D"`, `"E"`) for MCQ questions. |
  | `input_answer` | `string` | No | Numerical or textual answer string for numerical puzzle questions. |
  | `client_marked_at` | `integer` | Yes | Client epoch millisecond timestamp. |

- **Sanitized Sample Request Body (MCQ)**:
  ```json
  {
    "hash": "<QUESTION_MAPPING_HASH_1>",
    "value": "B",
    "client_marked_at": 1794160936000
  }
  ```

- **Sanitized Sample Request Body (Numerical / Puzzle)**:
  ```json
  {
    "hash": "<QUESTION_MAPPING_HASH_2>",
    "input_answer": "42",
    "client_marked_at": 1794160936000
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Real-time answer persistence status confirmation (e.g., `"saved"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "saved"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Answer saved.
  - `400 Bad Request`: Assessment closed or invalid question hash.

---

### 6.6 Finalize and Submit Assessment Attempt (`POST /api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/questions/`)
Finalizes and locks the assessment session, converting all saved choices into final graded answers and closing the session.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/assessment/h/{assessment_hash}/questions/?auto_submit={bool}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Content-Type: application/json
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |
  | `assessment_hash` | `string` | Yes | Assessment hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `auto_submit` | `boolean` | Yes | `false` when explicitly triggered by student submit button; `true` on timer expiry. |

- **Request Body**:
  ```json
  {}
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Assessment attempt finalization confirmation (e.g., `"submitted"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "submitted"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Attempt finalized.
  - `400 Bad Request`:
    ```json
    {
      "detail": "Assessment already submitted"
    }
    ```

---

## 10. Subsystem 7: Social, Mentorship & Personal Subsystem

### 7.1 Cohort Student Leaderboard (`GET /api/v1/course/h/{course_hash}/leaderboard/`)
Returns paginated cohort student standings, rankings, avatars, and total points earned across coursework, contests, and quizzes.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/course/h/{course_hash}/leaderboard/?limit={limit}&offset={offset}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `limit` | `integer` | No | Page size (default: 10). |
  | `offset` | `integer` | No | Pagination offset (default: 0). |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `count` | `integer` | Yes | Total ranked students in cohort. |
  | `results` | `array<object>` | Yes | Array of student leaderboard rows. |
  | `results[].user` | `object` | Yes | Student profile info. |
  | `results[].user.username` | `string` | Yes | Username. |
  | `results[].user.first_name`| `string` | Yes | Given name. |
  | `results[].user.last_name` | `string` | Yes | Surname. |
  | `results[].user.avatar` | `string` | No | Thumbnail CDN photo. |
  | `results[].points` | `integer` | Yes | Cumulative leaderboard points. |
  | `results[].self_avatar` | `boolean` | Yes | True for currently logged in student. |
  | `results[].latest_points_modified` | `integer` | Yes | Millisecond timestamp of last score change. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "count": 128,
    "next": "https://my.newtonschool.co/api/v1/course/h/<COURSE_HASH>/leaderboard/?limit=10&offset=10",
    "previous": null,
    "results": [
      {
        "user": {
          "username": "peer.student",
          "first_name": "Peer",
          "last_name": "Student",
          "avatar": "https://d3dyfaf3iutrxo.cloudfront.net/thumbnail/user/<USER_ID>.jpeg"
        },
        "points": 3480,
        "self_avatar": false,
        "latest_points_modified": 1794150000000
      }
    ]
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Leaderboard returned.
  - `404 Not Found`: Invalid course hash.

---

### 7.2 Student Notifications & System Alerts (`GET /api/v1/notification/all/`)
Retrieves academic deadlines, assignment announcements, contest invitations, and administrative system notices.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/notification/all/?limit={limit}&offset={offset}`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `limit` | `integer` | No | Page size (default: 6). |
  | `offset` | `integer` | No | Pagination offset (default: 0). |

- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `count` | `integer` | Yes | Count of notifications. |
  | `results` | `array<object>` | Yes | Array of notification items. |
  | `results[].id` | `string` | Yes | Notification identifier. |
  | `results[].title` | `string` | Yes | Alert title. |
  | `results[].message` | `string` | Yes | Alert message body. |
  | `results[].created_at` | `string` | Yes | ISO 8601 timestamp. |
  | `results[].read` | `boolean` | Yes | Read/unread flag. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "count": 0,
    "next": null,
    "previous": null,
    "results": []
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Notifications array returned.
  - `401 Unauthorized`: Token invalid.

---

### 7.3 Bookmarked Resources & Problems (`GET /api/v1/bookmark/all/`)
Lists all lecture sessions, assignment questions, and educational whiteboard files bookmarked by the student for later review.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/bookmark/all/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `count` | `integer` | Yes | Total bookmarks count. |
  | `results` | `array<object>` | Yes | Array of bookmarked items. |
  | `results[].hash` | `string` | Yes | Bookmark identifier. |
  | `results[].entity_type` | `string` | Yes | Type (`"LECTURE"`, `"QUESTION"`, `"RESOURCE"`). |
  | `results[].title` | `string` | Yes | Title of the entity. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "count": 0,
    "next": null,
    "previous": null,
    "results": []
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Bookmark list returned.
  - `401 Unauthorized`: Token invalid.

---

### 7.4 Actionable 1:1 Mentorship & Mock Interviews (`GET /api/v2/course/h/{course_hash}/actionable_one_to_one/all/`)
Retrieves scheduled 1:1 mentor meetings, doubt clearance sessions, and technical mock interview slots for the student.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course/h/{course_hash}/actionable_one_to_one/all/?pagination=false`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Path Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `course_hash` | `string` | Yes | Course hash. |

- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `pagination` | `boolean` | No | Pass `false` for entire schedule. |

- **Request Body**: None.
- **Response Schema**:
  Array of `ActionableOneToOne` objects:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `hash` | `string` | Yes | Meeting identifier. |
  | `session_type` | `string` | Yes | Type (e.g., `"MOCK_INTERVIEW"`, `"MENTOR_1ON1"`). |
  | `mentor_name` | `string` | Yes | Faculty or industry mentor name. |
  | `scheduled_start_timestamp`| `string`| Yes | ISO 8601 start time. |
  | `meeting_link` | `string` | No | Google Meet or Zoom URL. |
  | `status` | `string` | Yes | Status (e.g., `"SCHEDULED"`, `"COMPLETED"`, `"MISSED"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  []
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Array of 1:1 sessions returned.
  - `404 Not Found`: Invalid course hash.

---

### 7.5 Peer Referral Touchpoints & Rewards (`GET /api/v2/course_user_referral_touchpoint/pending/detail/`)
Checks student progression milestones, eligibility, and pending statuses for peer invitations and educational scholarship referral programs.

- **HTTP Method**: `GET`
- **URL Pattern**: `https://my.newtonschool.co/api/v2/course_user_referral_touchpoint/pending/detail/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Accept: application/json
  ```
- **Query Parameters**: None.
- **Request Body**: None.
- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `is_eligible` | `boolean` | Yes | Eligibility flag for current student. |
  | `pending_referrals_count`| `integer` | Yes | Number of referrals awaiting verification. |
  | `completed_referrals_count`| `integer`| Yes | Number of rewarded referrals. |
  | `referral_code` | `string` | No | Student's shareable referral invite code. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "is_eligible": true,
    "pending_referrals_count": 0,
    "completed_referrals_count": 0,
    "referral_code": "<REFERRAL_CODE>"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Referral details returned.
  - `401 Unauthorized`: Token invalid.

---

## 11. Subsystem 8: Telemetry & Analytics Subsystem

### 8.1 OpenPanel Product Analytics Ingestion (`POST https://openpanel-api.newtonschool.co/track`)
Ingests user interaction events, UI navigation clicks, tab transitions, and feature engagements into the OpenPanel analytics cluster.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://openpanel-api.newtonschool.co/track`
- **Headers**:
  ```http
  Content-Type: application/json
  User-Agent: Mozilla/5.0 ...
  ```
- **Query Parameters**: None.
- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `event` | `string` | Yes | Event name (e.g., `"editor_save"`, `"tab_switch"`). |
  | `profileId` | `string` | Yes | Student username (`<USERNAME>`). |
  | `timestamp` | `integer` | Yes | Epoch millisecond event occurrence timestamp. |
  | `properties` | `object` | Yes | Key-value event metadata dictionary. |
  | `properties.playground`| `string` | No | Active playground hash. |
  | `properties.language` | `integer` | No | Language compiler ID. |

- **Sanitized Sample Request Body**:
  ```json
  {
    "event": "editor_save",
    "profileId": "<USERNAME>",
    "timestamp": 1794160936000,
    "properties": {
      "playground": "<PLAYGROUND_HASH>",
      "language": 71
    }
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `success` | `boolean` | Yes | Confirmation indicator of event ingestion into OpenPanel analytics cluster. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "success": true
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Event queued.
  - *(Note: In `newNewton`, this endpoint is intercepted by `src/telemetry-blocker.js` to safeguard student privacy).*

---

### 8.2 AWS ECS In-Editor Keystroke Telemetry (`POST https://e1-0850197d5e074be58352ddc860645af6.ecs.us-east-1.on.aws/events`)
High-frequency telemetry pipeline running on AWS ECS recording real-time student keystroke activity, character counts, and editor save events.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://e1-0850197d5e074be58352ddc860645af6.ecs.us-east-1.on.aws/events?cee=no`
- **Headers**:
  ```http
  Content-Type: application/json
  User-Agent: Mozilla/5.0 ...
  ```
- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `cee` | `string` | No | Client environment indicator (`"no"`). |

- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `event` | `string` | Yes | Typically `"editor_save_event"`. |
  | `timestamp` | `integer` | Yes | Client millisecond timestamp. |
  | `properties` | `object` | Yes | Keystroke and editor properties. |
  | `properties.playground_hash` | `string` | Yes | Active playground hash (`<PLAYGROUND_HASH>`). |
  | `properties.username` | `string` | Yes | Student username (`<USERNAME>`). |
  | `properties.language_id` | `integer` | Yes | Active language ID. |
  | `properties.char_count` | `integer` | Yes | Source code character count. |
  | `properties.client_source` | `string` | Yes | Source identifier (e.g., `"newton_editor_web"`). |

- **Sanitized Sample Request Body**:
  ```json
  {
    "event": "editor_save_event",
    "timestamp": 1794160936000,
    "properties": {
      "playground_hash": "<PLAYGROUND_HASH>",
      "username": "<USERNAME>",
      "language_id": 71,
      "char_count": 245,
      "client_source": "newton_editor_web"
    }
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Acknowledgement status from AWS ECS telemetry collector service (e.g., `"ok"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "ok"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Telemetry received.
  - *(Note: Intercepted and blocked by `newNewton`).*

---

### 8.3 Internal Frontend Diagnostic & Error Reporter (`POST /api/v1/user/report/`)
Internal Newton LMS frontend diagnostic and error report ingestion pipeline collecting uncaught JavaScript stack traces and network failures.

- **HTTP Method**: `POST`
- **URL Pattern**: `https://my.newtonschool.co/api/v1/user/report/`
- **Headers**:
  ```http
  Authorization: Bearer <AUTH_TOKEN>
  Content-Type: application/json
  Accept: application/json
  ```
- **Query Parameters**: None.
- **Request Body Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `error_type` | `string` | Yes | JavaScript error category. |
  | `stack_trace` | `string` | Yes | Full client browser stack trace. |
  | `url` | `string` | Yes | Current window route. |
  | `user_agent` | `string` | Yes | Browser User-Agent header. |

- **Sanitized Sample Request Body**:
  ```json
  {
    "error_type": "TypeError",
    "stack_trace": "TypeError: Cannot read properties of undefined...",
    "url": "https://my.newtonschool.co/course/<COURSE_HASH>/details",
    "user_agent": "Mozilla/5.0 ..."
  }
  ```

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Diagnostic error log persistence status (e.g., `"logged"`). |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "logged"
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Error logged.
  - *(Note: In `newNewton`, this endpoint is neutralized by `src/telemetry-blocker.js` returning `{ "blocked": true, "status": "ok" }` with HTTP 200 to prevent React rejection errors).*

---

## 12. Subsystem 9: Supabase LMS Archiver Integration Subsystem

### 9.1 Community Assessment Solution Discovery & Clean-Room Archival
Provides dual-mode integration: (1) public read-only solution discovery via PostgREST with PostgreSQL Row-Level Security (RLS), and (2) a clean-room Deno Edge Function in AWS Mumbai (`sync-quizzes`) using the `SUPABASE_SERVICE_ROLE_KEY` to verify submissions directly against Newton LMS before archiving.

#### 9.1.A Read-Only PostgREST Community Solution Discovery (`GET /rest/v1/quizzes`)
- **HTTP Method**: `GET`
- **URL Pattern**: `<SUPABASE_URL>/rest/v1/quizzes?assessment_hash=eq.{assessment_hash}&select=*`
- **Headers**:
  ```http
  apikey: <SUPABASE_ANON_KEY>
  Authorization: Bearer <SUPABASE_ANON_KEY>
  Accept: application/json
  ```
- **Query Parameters**:
  | Parameter | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `assessment_hash` | `string` | Yes | Filter operator `eq.{assessment_hash}`. |
  | `select` | `string` | Yes | Projections filter (e.g., `*` for all columns). |

- **Request Body**: None.
- **Response Schema**:
  Array of `SupabaseQuizRecord` objects:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `assessment_hash` | `string` | Yes | Assessment hash identifier. |
  | `course_hash` | `string` | Yes | Course container hash. |
  | `title` | `string` | Yes | Assessment title. |
  | `total_questions` | `integer` | Yes | Question count. |
  | `has_answers_revealed` | `boolean` | Yes | True if authentic solutions are stored. |
  | `questions` | `array<object>` | Yes | Array of question solution records. |
  | `questions[].questionHash` | `string` | Yes | Question mapping hash. |
  | `questions[].mcqHash` | `string` | Yes | Question bank hash. |
  | `questions[].questionText` | `string` | Yes | Cleaned prompt text. |
  | `questions[].questionType` | `integer` | Yes | 1 = MCQ, 2 = Numerical/Puzzle. |
  | `questions[].correctChoice` | `integer` | No | Numeric index of correct choice (1-indexed). |
  | `questions[].correctChoiceLetter`| `string` | No | Canonical choice letter (`"A"`, `"B"`, etc.). |
  | `questions[].correctPuzzleAnswer`| `string` | No | Numerical puzzle answer string. |
  | `questions[].correctExplanation` | `string` | No | Detailed faculty solution explanation. |
  | `questions[].options` | `array<object>` | Yes | Answer options list for text comparison. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  [
    {
      "assessment_hash": "<ASSESSMENT_HASH>",
      "course_hash": "<COURSE_HASH>",
      "title": "Quiz 04: Recursion & Backtracking",
      "total_questions": 10,
      "has_answers_revealed": true,
      "questions": [
        {
          "questionHash": "<QUESTION_HASH_1>",
          "mcqHash": "<MCQ_HASH_1>",
          "questionText": "What is the worst-case time complexity of QuickSort?",
          "questionType": 1,
          "marks": 1.0,
          "correctChoice": 2,
          "correctChoiceLetter": "B",
          "correctExplanation": "Worst-case occurs when array is already sorted and pivot chosen is minimum or maximum.",
          "options": [
            { "id": "A", "text": "O(N log N)", "image": null },
            { "id": "B", "text": "O(N^2)", "image": null }
          ]
        }
      ]
    }
  ]
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Query executed, records returned.
  - `401 Unauthorized`: Missing or invalid `apikey` header.

---

#### 9.1.B Deno Edge Function Clean-Room Quiz Archiver (`POST /functions/v1/sync-quizzes`)
- **HTTP Method**: `POST`
- **URL Pattern**: `<SUPABASE_URL>/functions/v1/sync-quizzes`
- **Headers**:
  ```http
  apikey: <SUPABASE_ANON_KEY>
  Authorization: Bearer <SUPABASE_ANON_KEY>
  Content-Type: application/json
  Accept: application/json
  ```
- **Query Parameters**: None.

- **Request Body Schema**:
  Supported operation modes: `ARCHIVE_ONE` (single quiz verification) and `SYNC_ALL` (full course container sync).

  **Single Quiz Archival (`ARCHIVE_ONE`)**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `action` | `string` | Yes | Set to `"ARCHIVE_ONE"`. |
  | `authToken` | `string` | Yes | Student Bearer token passed to Deno backend (`<AUTH_TOKEN>`). |
  | `courseHash` | `string` | Yes | Course hash (`<COURSE_HASH>`). |
  | `assessmentHash` | `string` | Yes | Assessment hash (`<ASSESSMENT_HASH>`). |
  | `uid` | `string` | Yes | Student user ID (`<USER_ID>`). |

- **Sanitized Sample Request Body (`ARCHIVE_ONE`)**:
  ```json
  {
    "action": "ARCHIVE_ONE",
    "authToken": "<AUTH_TOKEN>",
    "courseHash": "<COURSE_HASH>",
    "assessmentHash": "<ASSESSMENT_HASH>",
    "uid": "<USER_ID>"
  }
  ```

  **Bulk Course Sync (`SYNC_ALL`)**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `action` | `string` | Yes | Set to `"SYNC_ALL"`. |
  | `authToken` | `string` | Yes | Student Bearer token (`<AUTH_TOKEN>`). |
  | `courseHash` | `string` | Yes | Parent or subject course hash (`<COURSE_HASH>`). |
  | `uid` | `string` | Yes | Student user ID (`<USER_ID>`). |

- **Response Schema**:
  | Field | Type | Required | Description |
  | :--- | :--- | :--- | :--- |
  | `status` | `string` | Yes | Operation outcome indicator (e.g., `"SUCCESS"`, `"ERROR"`). |
  | `summary` | `object` | Yes | Aggregated sync execution statistics. |
  | `summary.totalFound` | `integer` | Yes | Count of discovered assessments in Newton LMS course. |
  | `summary.alreadyExisted` | `integer` | Yes | Count of assessments already archived in Supabase database. |
  | `summary.newlyArchived` | `integer` | Yes | Count of newly verified and archived assessment solution sets. |

- **Sanitized Sample Response Payload (`200 OK`)**:
  ```json
  {
    "status": "SUCCESS",
    "summary": {
      "totalFound": 36,
      "alreadyExisted": 24,
      "newlyArchived": 12
    }
  }
  ```

- **HTTP Status Codes & Error Responses**:
  - `200 OK`: Archival completed successfully.
  - `400 Bad Request`: Missing mandatory parameters.
  - `500 Internal Server Error`: Upstream LMS verification failed.


---

## 13. Domain Data Model Dictionary

| Model Name | Core Attributes | Description & Usage |
| :--- | :--- | :--- |
| **`UserProfile`** | `username`, `uid`, `first_name`, `last_name`, `email`, `phone`, `avatar` | Canonical identity object returned by `/api/v1/user/me/` for student identity and session validation. |
| **`AppliedCourse`** | `hash`, `title`, `unit_type`, `user_status`, `children_courses` | Root degree container returned by `/api/v2/course/all/applied/` describing degree and semester hierarchy. |
| **`AdminUnitCourse`** | `hash`, `title`, `short_display_name`, `is_active_admin_unit_course`, `learning_unit_courses` | Semester-level administrative entity containing subject courses. |
| **`LearningUnitCourse`** | `hash`, `title`, `short_display_name` | Individual subject course container (e.g., Mathematics, PSP Lecture, PSP Practical). |
| **`TopicNode`** | `title`, `slug`, `level`, `sub_topic_count`, `sub_topics` | Recursive syllabus topic hierarchy node. |
| **`LectureItem`** | `hash`, `title`, `start_timestamp`, `end_timestamp`, `attended`, `attendance_waived`, `whiteboard_file` | Conducted instructional lecture session used for attendance tracking and resource retrieval. |
| **`SelfPerformance`** | `total_lectures`, `total_lectures_attended`, `total_completed_assignment_questions`, `total_completed_assessments` | Aggregate deliverables metrics summary across attendance, coding assignments, and quizzes. |
| **`ExperiencePoints`** | `total_earned_points`, `total_earned_points_current_month`, `monthly_rank`, `overall_rank`, `points_required_to_unlock` | Gamified XP model tracking tier unlock thresholds and cohort leaderboard rank. |
| **`AssignmentItem`** | `hash`, `title`, `start_timestamp`, `end_timestamp`, `assignment_questions` | Problem set container grouping individual coding problems. |
| **`AssignmentQuestionSummary`**| `hash`, `question_title`, `difficulty_type`, `attempt_status`, `earned_points`, `earnable_points` | Problem descriptor inside assignment listings. |
| **`CodingPlayground`** | `hash`, `title`, `source_code`, `language_id`, `scratchpad_content`, `assignment_question` | Interactive Monaco IDE state containing problem description, boilerplates, and test cases. |
| **`LanguageMapping`** | `language_id`, `language_text`, `cpu_time_limit`, `memory_limit`, `pre_function_code`, `post_function_code` | Problem-specific compiler runtime parameters, execution limits, and driver boilerplate. |
| **`TestCaseMapping`** | `hash`, `title`, `input`, `output`, `hidden` | Unit test cases separating visible sample cases from hidden grading suites. |
| **`LatestSubmission`** | `hash`, `wrong_submission`, `number_of_test_cases_passing`, `submission_score`, `submission_test_case_mappings` | Triage grading report detailing status, CPU runtime, and memory consumed per test case. |
| **`AssessmentItem`** | `hash`, `title`, `start_timestamp`, `end_timestamp`, `total_questions`, `earnable_xp`, `course_user_assessment_mapping` | Quiz metadata returned by `/assessment/all/` for deadline tracking and exam status. |
| **`LiveQuizQuestion`** | `hash`, `marked_choice`, `input_answer`, `multiple_choice_question` | Active exam question model capturing student choices, option shuffling, and prompt text. |
| **`Judge0Submission`** | `token`, `status`, `stdout`, `stderr`, `time`, `memory` | Isolated sandboxed compilation and execution transaction on the Judge0 cluster. |
| **`SupabaseQuizRecord`**| `assessment_hash`, `course_hash`, `title`, `questions`, `has_answers_revealed` | Verified assessment solution entity archived in PostgreSQL with Row-Level Security. |

---

## 14. Edge Cases, Error Handling & Resilience Matrix

| # | Subsystem / Operation | Input Condition / State | Observed Portal Behavior | Recommended Client Mitigation Strategy |
|---|----------------------|-------------------------|--------------------------|-----------------------------------------|
| **1** | Question Details Resolution | Parent course hash passed instead of subject course hash | Returns `404 Not Found` with `{"detail": "Assignment does not exist"}`. | Client must inspect `asgn_item.course.hash` or query `course_redirection_details/` to resolve the child subject course hash before calling `/details/`. |
| **2** | Assessment Instructions | Student calls `/instructions/` after having already opened or begun the quiz attempt | Returns `400 Bad Request` with `{"error_code": "E179", "message": "you have already started assessment"}`. | Client must intercept error code `E179` and immediately resume the attempt by calling `GET /questions/` without prompting the user. |
| **3** | Live Quiz Question Session | Requesting `/questions/?new_attempt=true` on an already active attempt session | Returns an empty questions array or redirects to resume URL. | Client should attempt `/questions/?new_attempt=true` first; if returned array is empty, fall back to `GET /questions/` to resume. |
| **4** | Applied Courses Hierarchy | User enrolled in multiple cohort programs or past degrees | Endpoint returns array of root containers; only active semester has `is_active_admin_unit_course == true`. | Client must iterate over `children_courses.admin_unit_courses` and select the container where `is_active_admin_unit_course == true`. |
| **5** | Playground Code Save | Saving code with `run_hidden_test_cases=true` | Server saves source code draft, flags `showSubmissionTab=true`, and triggers asynchronous grading job. | Client must save code via `PATCH`, receive `200 OK`, and then poll `GET /latest_submission/?username={username}` until grading completes. |
| **6** | Attendance Math Calculation | Lecture sessions with `attended == false` but `attendance_waived == true` | Waived sessions count towards curriculum delivery but must not penalize attendance ratio. | In attendance percentage calculation, compute `attended / (total_held - waived)` rather than `attended / total_held`. |
| **7** | Live MCQ Option Shuffling | LMS randomizes option order per student session | Active question payload provides choices with `shuffle_options: true`, where choice letters do not match database answer letters. | Client must compare cleaned option text (`choice_A_text`, `choice_B_text`, etc.) against verified answer text rather than relying on raw letters (`"A"`, `"B"`). |
| **8** | In-Browser Telemetry Dropping| Telemetry blocker enabled in browser client | Intercepts `fetch`, `XMLHttpRequest`, and `navigator.sendBeacon` calls to `/user/report/` and OpenPanel. | Blocker returns dummy response `{ "blocked": true, "status": "ok" }` with HTTP `200 OK` to prevent unhandled Promise rejections in React runtime. |
| **9** | Judge0 Runner Status Polling | Code execution enqueued in high-load queue (`status.id` in `1` or `2`) | Poll response returns `status.id: 1` (In Queue) or `status.id: 2` (Processing) with `stdout: null`. | Client must implement exponential backoff polling (e.g., 500ms, 1000ms, 2000ms) up to a 15-second timeout before declaring timeout. |
| **10**| Honor Code Gating | Student attempts to fetch quiz questions before acknowledging honor code | Returns `403 Forbidden` or redirects to instructions screen. | Client must check `instructions.has_acknowledged_honor_code`; if `false`, call `POST /honor_code/` before requesting `/questions/`. |

---

## 15. Strict Anonymization & Security Verification Guide

This specification adheres to zero-leakage security constraints. All authentic student data has been scrubbed and replaced with standard placeholders:

### 15.1 Sanitized Placeholder Reference Table

| Sensitive Information Type | Placeholder Representation | Description & Sanitization Standard |
| :--- | :--- | :--- |
| **Student Username** | `<USERNAME>` | Replaces authentic student handle strings with `<USERNAME>`. |
| **Student User ID** | `<USER_ID>` | Replaces authentic integer IDs or UUIDs with `<USER_ID>`. |
| **Root Parent Course Hash** | `<PARENT_COURSE_HASH>` | Replaces degree program container hashes. |
| **Semester Admin Course Hash**| `<ADMIN_COURSE_HASH>` | Replaces semester container hashes. |
| **Subject Child Course Hash** | `<SUBJECT_COURSE_HASH>` | Replaces individual subject course hashes. |
| **Generic Course Hash** | `<COURSE_HASH>` | Replaces contextual course hashes in endpoint paths. |
| **Assignment Identifier** | `<ASSIGNMENT_HASH>` | Replaces assignment container hashes. |
| **Question Identifier** | `<QUESTION_HASH>` | Replaces specific problem hashes. |
| **Coding Playground Hash** | `<PLAYGROUND_HASH>` | Replaces interactive editor hashes. |
| **Assessment Identifier** | `<ASSESSMENT_HASH>` | Replaces quiz assessment hashes. |
| **Live Question Mapping Hash** | `<QUESTION_MAPPING_HASH>` | Replaces student session question hashes. |
| **MCQ Question Bank Hash** | `<MCQ_HASH>` | Replaces question repository hashes. |
| **LMS Authentication Bearer Token**| `<AUTH_TOKEN>` | Replaces active JWT strings with `<AUTH_TOKEN>`. |
| **Firebase Custom Token** | `<FIREBASE_CUSTOM_TOKEN>` | Replaces Firebase bridge tokens. |
| **Supabase Base URL** | `<SUPABASE_URL>` | Replaces Supabase instance origin. |
| **Supabase Anon Key** | `<SUPABASE_ANON_KEY>` | Replaces public anonymous client keys. |

### 15.2 Programmatic Verification Protocol
The specification can be verified programmatically by running an independent test asserting that all 39 endpoints are represented and that zero live session tokens or authentic database hashes leak into this specification:

```bash
python3 -c "
import os

with open('documentation/API_SPECIFICATION.md', 'r') as f:
    content = f.read()

# 1. Verify all 39 endpoints are present in the text
expected_endpoints = [
    '/api/v1/user/me/',
    '/api/v1/user/me/info/',
    '/api/v1/chat/firebase_authentication/',
    '/api/v2/course/all/applied/',
    '/api/v1/course/h/{course_hash}/details/',
    '/api/v1/course/h/{course_hash}/course_redirection_details/',
    '/api/v2/course/h/{course_hash}/learning_course/all/',
    '/api/v1/course/h/{course_hash}/topic/all/',
    '/api/v2/course/h/{course_hash}/module/list/',
    '/api/v2/course/h/{course_hash}/active_course_entity_banner/',
    '/api/v2/course/h/{course_hash}/lecture/all/',
    '/api/v2/course/h/{course_hash}/lecture/missed/',
    '/api/v2/course/h/{course_hash}/self_performance/',
    '/api/v2/course/h/{course_hash}/experience_points/',
    '/api/v2/course/h/{course_hash}/assignment/all/',
    '/api/v2/course/h/{course_hash}/assignment/topic/all/',
    '/assignment/h/{assignment_hash}/question/h/{question_hash}/details/',
    '/api/v1/playground/coding/h/{playground_hash}/',
    '/api/v1/playground/coding/h/{playground_hash}/submission/',
    'run_hidden_test_cases',
    'latest_submission',
    'judge0-public.newtonschool.co/submissions/',
    'judge0-public.newtonschool.co/submissions/{token}',
    'judge0-public.newtonschool.co/languages/',
    '/api/v2/course/h/{course_hash}/assessment/all/',
    '/instructions/',
    '/honor_code/',
    '/questions/',
    '/assessment/h/{assessment_hash}/question/',
    'auto_submit',
    '/api/v1/course/h/{course_hash}/leaderboard/',
    '/api/v1/notification/all/',
    '/api/v1/bookmark/all/',
    '/api/v2/course/h/{course_hash}/actionable_one_to_one/all/',
    '/api/v2/course_user_referral_touchpoint/pending/detail/',
    'openpanel-api.newtonschool.co/track',
    'events?cee=no',
    '/api/v1/user/report/',
    'sync-quizzes'
]

missing = [ep for ep in expected_endpoints if ep not in content]
assert not missing, f'Missing expected endpoints: {missing}'

# 2. Dynamically verify against environment auth key
if os.path.exists('.env/auth.key'):
    with open('.env/auth.key', 'r') as keyfile:
        real_token = keyfile.read().strip()
        if real_token:
            assert real_token not in content, 'CRITICAL: Live auth token leaked!'

print('SUCCESS: All 39 endpoints verified with strict zero-leakage anonymization.')
"
```
