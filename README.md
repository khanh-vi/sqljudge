<h1 align="center">SQL Judge</h1>

<p align="center">
  An online judge for database courses: students write T-SQL, and it is graded on a real SQL Server.
</p>

<p align="center">
  <a href="https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <img alt="Rust" src="https://img.shields.io/badge/backend-Rust%20%2B%20Axum-b7410e">
  <img alt="Next.js" src="https://img.shields.io/badge/frontend-Next.js%2015-black">
  <img alt="SQL Server" src="https://img.shields.io/badge/judging-SQL%20Server-a4262c">
</p>

<p align="center">
  <a href="https://sqljudge-98ne.vercel.app"><b>Live demo</b></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

![Solving a T-SQL problem, with the database schema next to the editor](docs/images/workspace.png)

SQL Judge was built for an introductory database course taught with SQL Server. Students practise in the browser with the same T-SQL they use in class, and instructors get classrooms, contests and a problem editor on top of the same grader. The interface is in Vietnamese.

## Features

**Practice**
- 35 T-SQL problems on two course databases, sales (QLBH) and academic management (QLGV).
- Each submission is checked against public and hidden datasets. Expected results come from running the reference solution, so there are no hand-written answer files.
- Relational algebra, functional dependency and ER diagram exercises. Relational algebra is translated to T-SQL, and ER diagrams are converted to a relational schema.

**Contests**
- ICPC and IOI scoring, with live standings and scoreboard freeze.
- A similarity report that ranks suspicious pairs of submissions, shows the evidence behind each score and leaves the decision to the instructor.

**Classrooms**
- Classes joined by invite code, assignments with deadlines and late submissions, and a gradebook with CSV export.
- A problem editor that runs the reference solution before a problem is saved.

## Screenshots

| Contest standings | Similarity report |
| --- | --- |
| ![Contest standings with ICPC scoring](docs/images/standings.png) | ![Evidence for two similar submissions](docs/images/plagiarism.png) |

![Drawing an ER diagram and reading the resulting relational schema](docs/images/er-diagram.png)

<sub>The standings, similarity report and ER screenshots use sample data.</sub>

## How it works

```mermaid
flowchart LR
    Browser["Next.js web app"] -->|REST| API["Axum API"]
    API -->|live results| Browser
    API <--> DB[("PostgreSQL<br/>accounts, problems, submissions")]
    API --> Queue["Judge workers"]
    Queue --> Sandbox[("SQL Server sandbox")]
```

1. The API parses the submitted SQL and rejects statements that are not allowed before anything runs.
2. A judge worker creates a separate schema for the submission in the sandbox database and loads the problem's data.
3. The query runs there with a time limit, under a login that has only the permissions it needs.
4. The result is compared with the reference solution on every dataset, and the verdict is pushed to the browser.

| Part | Technology |
| --- | --- |
| Web app | Next.js 15, React 19, TypeScript, Monaco Editor |
| API and judge | Rust, Axum, Tokio |
| Application data | PostgreSQL 16 |
| T-SQL judging | SQL Server 2022 in Docker, Azure SQL in production |

## Quick start

You need [Docker](https://www.docker.com/products/docker-desktop/) with at least 4 GB of memory.

```bash
git clone https://github.com/khanh-vi/sqljudge.git
cd sqljudge
cp deploy/.env.example deploy/.env    # then change every password in it
docker compose -f deploy/docker-compose.yml up --build
```

The first build downloads SQL Server and compiles the backend, so it takes a while. Then open <http://localhost:3000> and sign in as `admin` with the `INITIAL_ADMIN_PASSWORD` you set.

To add sample students, a contest and a class, run this in another terminal (Python 3.10 or later):

```bash
python scripts/seed_demo.py
```

To work on the interface only, run it with built-in sample data and no backend:

```bash
cd frontend
npm ci
npm run dev
```

## Project structure

```text
backend/sqljudge-server/   REST API, authentication, judge workers
crates/fulgor-core/        Shared types, verdicts, value normalisation
crates/fulgor-ast/         SQL parsing, statement firewall, similarity analysis
crates/fulgor-judge/       Database sandboxes and result comparison
compiler/fulgor-wasm/      WebAssembly build of the SQL checker
frontend/                  Next.js web app
problem-bank/              Problems, datasets and ER exercises
migrations/                PostgreSQL schema
deploy/                    Docker Compose and database setup
scripts/                   Demo data, problem checks, load and contest tests
legacy/django/             The first version of the project, kept for reference
```

## Documentation

The guides are in Vietnamese unless noted.

- [Run locally](docs/chay-tren-may.md): setup, sample data and troubleshooting
- [Deploy](docs/trien-khai.md): Vercel, Render, Neon and Azure SQL
- [Write a problem](docs/dinh-dang-de.md): problem format and checks
- [Theory practice](docs/on-thi.md): relational algebra, functional dependencies and ER diagrams
- [Contest tests](docs/kiem-thu-ky-thi.md) and [persistence tests](docs/kiem-thu-luu-du-lieu.md)
- [Result comparison benchmark](docs/benchmark.md) (English)

## Team

| Member | Area |
| --- | --- |
| [@khanh-vi](https://github.com/khanh-vi) | Team lead, interface, theory practice, similarity report |
| [@BaryuH](https://github.com/BaryuH) | Judge engine, SQL Server sandbox |
| [@TimoTino](https://github.com/TimoTino) | Contests, data persistence, deployment |
| [@Thinhhuynh1](https://github.com/Thinhhuynh1) | Classrooms, problem editor |

Contributions are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md).
