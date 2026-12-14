# Kế hoạch nhóm SQL Judge

Cập nhật: 11/12/2026 · Nhóm trưởng: KVi

## Tổng quan

Đợt này nhóm vẫn làm 4 tính năng chính: ôn tập, chấm bài, lớp học, kỳ thi. Hạn giữ nguyên: demo nội bộ 21/11, chốt tính năng 5/12, demo cuối 14/12.

Hai thay đổi so với kế hoạch ngày 07/11:

- **Nền tảng mới.** Từ 07/11 đến 14/11, Huy viết lại dự án: server bằng Rust (`backend/`, `crates/`), giao diện bằng Next.js (`frontend/`). Bản Django chuyển vào `legacy/django`, vẫn chạy được và vẫn có trong CI.
- **Chấm bằng SQL Server.** Môn học dạy trên SSMS nên sinh viên viết T-SQL (`TOP`, `GETDATE()`, `N'...'`). Bài nộp sẽ được chấm trên SQL Server thật (Azure SQL), không chấm trên SQLite hay MySQL nữa. Huy đã làm phần chạy bài trên SQL Server, mở cho sinh viên từ 23/11.

Tình trạng ngày 11/12, sau mốc chốt tính năng 5/12 ([repo](https://github.com/khanh-vi/sqljudge), việc chi tiết trên [bảng tiến độ](https://github.com/users/khanh-vi/projects/1)). Cả 4 tính năng chính đã có trên `main`; phần còn lại là đưa bản mới lên mạng và kiểm tra trước demo.

- **Chấm bài:** chấm T-SQL trên SQL Server theo dữ liệu của từng đề, đáp án tạo từ lời giải mẫu, chấm nhiều bài cùng lúc. Đã kiểm chứng trên Azure SQL thật: dừng bài quá giờ, dọn schema, cách ly, chặn bài phá hoại ([#26](https://github.com/khanh-vi/sqljudge/issues/26)). Hỗ trợ `column_names = "match"` ([#28](https://github.com/khanh-vi/sqljudge/issues/28)). Có script thử tải `scripts/load_test_sandbox.ps1` ([#27](https://github.com/khanh-vi/sqljudge/issues/27)), kết quả chưa ghi vào `docs/`.
- **Lưu dữ liệu:** tài khoản, đề, bài nộp, kỳ thi, lớp học lưu trong Postgres. Kiểm thử tắt/mở server đạt 20/20 trên máy và trên Render ([kiem-thu-luu-du-lieu.md](docs/kiem-thu-luu-du-lieu.md)); lần trên Render chạy ở bản fork của Trí, chưa chạy lại trên bản nhóm.
- **Đề:** 20 đề T-SQL trong `problem-bank/`: 10 đề của KVi (QLBH-01…05, QLGV-01…05) và 10 đề của Thịnh (QLBH-06…10, QLGV-06…10, [#36](https://github.com/khanh-vi/sqljudge/issues/36)), mỗi môi trường có 3 bộ ẩn, `check_problem_bank.py` báo cả 20 đề đạt. 3 đề mẫu tiếng Anh (`Employees`) ẩn khỏi trang Luyện tập, vẫn mở được bằng đường dẫn.
- **Giao diện:** đăng nhập, đăng ký; Luyện tập (đánh dấu đề đã giải/đã thử, tiến độ, nhóm đề theo bộ QLBH/QLGV, 8 chủ đề thống nhất), Làm bài, Bài nộp, Kỳ thi, Lớp học, trang cá nhân (tiến độ thật theo độ khó và chủ đề) đều nối với server thật. Có dữ liệu demo (`scripts/seed_demo.py`).
- **Lớp học:** tạo lớp, vào lớp bằng mã, bài tập có hạn nộp và nộp muộn, bảng điểm tính trên số bài được giao, xuất CSV; trang soạn đề và testcase cho giáo viên, kiểm tra lời giải mẫu trước khi lưu ([#33](https://github.com/khanh-vi/sqljudge/issues/33), [#34](https://github.com/khanh-vi/sqljudge/issues/34), [#35](https://github.com/khanh-vi/sqljudge/issues/35)).
- **Kỳ thi:** tạo kỳ thi, tham gia, bảng xếp hạng ICPC và IOI có đóng băng tính từ bài nộp thật. `scripts/test_contest.py` đạt 60/60 với 20 thí sinh ([kiem-thu-ky-thi.md](docs/kiem-thu-ky-thi.md)); còn chạy một lần đủ 100 thí sinh ([#32](https://github.com/khanh-vi/sqljudge/issues/32)).
- **Bài làm giống nhau** (KVi, đã merge ở [#52](https://github.com/khanh-vi/sqljudge/pull/52)): trang `/contests/<slug>/plagiarism`, chỉ ban tổ chức thấy (nút cạnh "Bảng xếp hạng"). Đây là luồng thứ hai cho buổi demo: giảng viên rà soát bài sau kỳ thi.
  - Chỉ xét bài **được điểm**: chép một câu sai không đem lại gì nên không tính. Hai bài được coi là một khi giống nhau sau khi bỏ khoảng trắng, chú thích, chữ hoa/thường, giá trị chuỗi và tên bí danh (kể cả tên cột đặt trong `WITH`).
  - Mỗi ca có điểm cộng trừ hiện rõ cho giảng viên: giữ nguyên chú thích mà không ai khác viết (+2), đổi hướng đột ngột sang đúng bài của người đã đúng trước (+2), cách viết hiếm trong số người giải đúng (+1/+2), câu lệnh dài (+1/+2), cùng IP hoặc từng nộp chung một câu sai (+1); trùng lời giải mẫu (−2), lời giải phổ biến (−3), câu lệnh rất ngắn (−2). Từ 4 điểm là nghi vấn cao, từ 2 điểm là cần xem.
  - Trang gồm danh sách ca, sổ điểm, diễn biến các lần nộp (ai nộp, đúng/sai, giống bài trùng bao nhiêu phần trăm, cách nhau bao lâu) và hai câu lệnh đặt cạnh nhau. Giảng viên đánh dấu "Cần gặp sinh viên" hoặc "Không vấn đề".
  - Dữ liệu demo: `python scripts/seed_demo.py --copy-case --skip-class` tạo một ca chép bài thật ở đề QLGV-05 (nộp qua API, chấm trên SQL Server). Trên máy, kỳ thi `it004-thuc-hanh-demo` có đúng 1 ca nghi vấn cao, 5 ca trùng lời giải mẫu xếp thấp.
  - Giới hạn: kết luận của giảng viên mới lưu trên trình duyệt; chưa bắt được bài chép có sửa logic (đổi thứ tự cột, thêm điều kiện) vì chỉ so khớp sau khi chuẩn hoá.
- **Ôn thi lý thuyết** (KVi, đã merge vào `main` qua PR #57, #65, #66): trang `/on-thi` cho sinh viên ôn đại số quan hệ, phụ thuộc hàm và vẽ sơ đồ ER.
  - **Đã xong:**
    - Thư viện dịch đại số quan hệ (ký hiệu chương 3) sang T-SQL: `frontend/src/lib/relalg.ts`. Có báo lỗi kèm dòng/cột và cho xem từng phép gán.
    - Thư viện phụ thuộc hàm: `frontend/src/lib/fd.ts`. Có bao đóng, khoá, dạng chuẩn, phủ tối thiểu, sinh đề theo số (seed) và chấm đáp án.
    - Trang `/on-thi`:
      - phần đại số quan hệ có sân tập, 7 đề và nộp bài chấm thật trên SQL Server;
      - phần phụ thuộc hàm có 4 dạng bài, tự nhập đề và xem lời giải từng bước.
    - 7 đề đại số quan hệ trên QLGV (`qlgv-ds01` … `qlgv-ds07`, tag `dai-so-quan-he`). Trang Làm bài của các đề này có link sang `/on-thi`.
    - Vẽ sơ đồ ER theo ký hiệu Chen (`frontend/src/lib/er.ts`, `ErPractice.tsx`): kéo thả, hoàn tác / làm lại, zoom, gõ dạng văn bản, tự chuyển sang lược đồ quan hệ, chấm so với đáp án. 8 đề ER01…ER08 ([#61](https://github.com/khanh-vi/sqljudge/issues/61)); đề và chấm hiện nằm ở giao diện, chuyển lên server ở #60.
    - Splitter đổi kích thước khung ở trang Làm bài và trang Ôn thi.
  - **Đã kiểm tra trên máy:**
    - `check_problem_bank.py` đạt cả 7 đề.
    - Nộp 28 trường hợp bằng `sv_demo_01`, kết quả đều đúng như dự kiến, gồm: không dùng phép gán, chuỗi 63 phép gán, phép chia, outer join, các phép sai cố ý.
    - Bài quá 64 KB bị giao diện chặn trước khi gửi.
    - Sơ đồ ER: 60 kiểm tra (`tests/er.test.ts`), mỗi đề có đáp án tự chấm 100% và một bài sai thường gặp bị bắt đúng chỗ.
    - `npm test` và typecheck đạt.
- **Triển khai:** giao diện <https://sqljudge-98ne.vercel.app> (Vercel, tài khoản KVi, chỉ deploy nhánh `main`; chỉ giữ một project Vercel). Server <https://sqljudge.onrender.com> (Render, tài khoản Huy), `/ready` báo Neon và Azure SQL đều sẵn sàng. **Ngày 11/12 server trên Render vẫn chạy code trước 7/12** (13 đề, chưa có API lớp học), tức chưa có các PR #47–#50; cần deploy lại `main` trước demo.
- **GitHub:** không bật branch protection (repo private ở gói Free không hỗ trợ, [#42](https://github.com/khanh-vi/sqljudge/issues/42)). Nhóm giữ quy ước: mọi thay đổi vào `main` qua PR.

Việc còn lại trước demo 14/12:

| Người | Việc | Issue |
| --- | --- | --- |
| Huy | Review PR Ôn thi; deploy `main` mới nhất lên Render và tìm lý do Render không tự deploy khi merge; sau deploy phải thấy 27 đề | [#53](https://github.com/khanh-vi/sqljudge/issues/53) |
| Huy | Sửa bộ ẩn QLGV để bộ ẩn của các đề đại số quan hệ khác bộ công khai, chạy lại `check_problem_bank.py` cho mọi đề QLGV | [#54](https://github.com/khanh-vi/sqljudge/issues/54) |
| Huy | Kiểm chứng hạn mức miễn phí Azure SQL (metric "Free amount remaining") | |
| Huy | Gộp tag `except` vào danh mục chủ đề (`tags.rs`), xem xét đưa `dai-so-quan-he` thành chủ đề; PR Ôn thi đã merge nên làm được ngay | [#59](https://github.com/khanh-vi/sqljudge/issues/59) |
| Trí | Kiểm tra bản nhóm trên mạng sau khi deploy: đăng nhập, nộp T-SQL, `test_persistence.py` trên `sqljudge.onrender.com`; sửa [trien-khai.md](docs/trien-khai.md) ghi đúng bản nhóm | [#31](https://github.com/khanh-vi/sqljudge/issues/31) |
| Trí | Chạy `test_contest.py` đủ 100 thí sinh, ghi kết quả | [#32](https://github.com/khanh-vi/sqljudge/issues/32) |
| Trí | Lưu kết quả ôn thi (phụ thuộc hàm, sơ đồ ER) và bộ đề cố định (cần API); phần ER làm sau #60; làm sau #31, #32, không kịp demo thì ghi vào báo cáo | [#56](https://github.com/khanh-vi/sqljudge/issues/56) |
| Thịnh | Thêm khoảng 8 đề đại số quan hệ (ít nhất 5 đề QLBH), tag `dai-so-quan-he` | [#55](https://github.com/khanh-vi/sqljudge/issues/55) |
| Huy, Thịnh | Đưa đề ER vào `problem-bank/er/`, chấm ER trên server (Huy), thêm loại đề ER vào trang soạn đề (Thịnh) | [#60](https://github.com/khanh-vi/sqljudge/issues/60) |
| Thịnh | Trang Làm bài hiện lại các lần nộp của mình (AC và chưa AC), tự nạp bài AC gần nhất khi mở đề; server thêm lọc bài nộp theo đề | [#58](https://github.com/khanh-vi/sqljudge/issues/58) |
| Thịnh | Soạn đề: lưu lại môi trường báo lỗi 500 khi đề đã có bài nộp sai | [#67](https://github.com/khanh-vi/sqljudge/issues/67) |
| Huy, Thịnh | Lời giải mẫu hỏng vẫn lưu được đề, sinh viên bị chấm WrongAnswer oan: Huy sửa phần chấm, Thịnh bắt chạy kiểm tra khi lưu | [#68](https://github.com/khanh-vi/sqljudge/issues/68) |
| Thịnh | Soạn đề: đề mới hiện ngay cho sinh viên, thêm trạng thái Nháp / Công khai và nút ẩn đề | [#69](https://github.com/khanh-vi/sqljudge/issues/69) |
| Thịnh | Soạn đề: chỉ người tạo hoặc admin được sửa đề và môi trường; `PUT` slug chưa có trả 404; sửa môi trường thì kiểm tra lại các đề đang dùng | [#70](https://github.com/khanh-vi/sqljudge/issues/70) |
| Thịnh | Soạn đề: chỉ nhận tag trong danh mục chủ đề (`date-time`, `division`); làm cùng #59 | [#71](https://github.com/khanh-vi/sqljudge/issues/71) |
| Thịnh | Soạn đề: các lỗi nhỏ (mã đề tiếng Việt, kết quả kiểm tra cũ, bài sai trống, thông báo tiếng Anh) | [#72](https://github.com/khanh-vi/sqljudge/issues/72) |
| Trí | Kỳ thi: thêm sửa và ẩn/xoá kỳ thi đã tạo | [#73](https://github.com/khanh-vi/sqljudge/issues/73) |
| Trí | Tạo kỳ thi: bỏ ô giả (bài giống nhau, hỏi đáp), mật khẩu có dấu cách, mã lớp phân biệt hoa thường, chặn kỳ thi đã qua, lỗi 500 khi quá dài | [#74](https://github.com/khanh-vi/sqljudge/issues/74) |
| Thịnh, Trí | Lớp học: vào lớp bằng mã mời thay vì mã lớp đoán được; chỉ giáo viên của lớp mới gắn kỳ thi vào lớp đó | [#75](https://github.com/khanh-vi/sqljudge/issues/75) |
| Thịnh | Lớp học: thêm sửa/xoá lớp và bài tập; học kỳ dài báo lỗi 500; chặn giao bài quá hạn | [#76](https://github.com/khanh-vi/sqljudge/issues/76) |
| Trí | Ẩn bài nộp trong kỳ thi chưa kết thúc (hiện ai cũng xem được kết quả, kể cả chưa đăng nhập, nên đóng băng bảng xếp hạng vô tác dụng) | [#79](https://github.com/khanh-vi/sqljudge/issues/79) |
| Trí | Kỳ thi đã kết thúc: nộp bài tính như luyện tập hoặc tắt nút nộp, đừng ghi "không tính điểm" rồi chặn 403 | [#80](https://github.com/khanh-vi/sqljudge/issues/80) |
| Huy | Trang làm bài kẹt ở "Đang chấm": server subscribe trước khi đọc DB, giao diện hỏi lại kết quả khi SSE lỗi | [#81](https://github.com/khanh-vi/sqljudge/issues/81) |
| Huy | Khởi động lại server thì chấm lại hoặc đánh dấu lỗi các bài còn `Pending`/`Judging` | [#82](https://github.com/khanh-vi/sqljudge/issues/82) |
| Huy | Làm bài: Việt hoá thông báo lỗi, bỏ token khỏi URL luồng SSE, hiện điểm server trả về | [#83](https://github.com/khanh-vi/sqljudge/issues/83) |
| Trí | Kỳ thi chưa bắt đầu (kể cả có mật khẩu) không trả danh sách đề qua API; làm cùng #69 | [#84](https://github.com/khanh-vi/sqljudge/issues/84) |
| Trí | Bỏ giáo viên tạo kỳ thi và admin khỏi bảng xếp hạng | [#85](https://github.com/khanh-vi/sqljudge/issues/85) |
| Trí | Kỳ thi: máy dùng chung không đăng ký được (lưu "đã đăng ký" theo tài khoản), bằng điểm thì đồng hạng, quyền xem báo cáo bài giống nhau, giảm tải SSE bảng xếp hạng | [#86](https://github.com/khanh-vi/sqljudge/issues/86) |
| Trí | Kỳ thi ẩn kết quả chấm cho đến khi kết thúc (giống thi thực hành ở trường): ẩn ở server cả lúc nộp bài, Chạy thử (bỏ so sánh với đáp án) và bảng xếp hạng | [#105](https://github.com/khanh-vi/sqljudge/issues/105) |
| Thịnh | Bài tập lớp chỉ tính bài đúng nộp sau lúc giao bài (hiện vừa vào lớp đã có điểm từ bài làm cũ) | [#87](https://github.com/khanh-vi/sqljudge/issues/87) |
| Thịnh | Lớp học: xoá thành viên và rời lớp, ẩn nút của giáo viên không phụ trách lớp, bảng điểm chi tiết theo bài tập | [#88](https://github.com/khanh-vi/sqljudge/issues/88) |
| Thịnh | Luyện tập: tìm không dấu, nút đăng nhập khi chưa đăng nhập, Việt hoá thông báo quá tải, trang đề tải lại khi đổi tài khoản | [#89](https://github.com/khanh-vi/sqljudge/issues/89) |
| Huy | Test chéo, soi lỗi phần Ôn thi (đại số quan hệ, phụ thuộc hàm, sơ đồ ER, splitter trang Làm bài); hạn 13/12 | [#62](https://github.com/khanh-vi/sqljudge/issues/62) |
| Trí | Test chéo, soi lỗi Lớp học, trang soạn đề, Luyện tập / Làm bài; hạn 13/12 | [#63](https://github.com/khanh-vi/sqljudge/issues/63) |
| Thịnh | Test chéo, soi lỗi Kỳ thi, bảng xếp hạng, bài làm giống nhau, tài khoản; hạn 13/12 | [#64](https://github.com/khanh-vi/sqljudge/issues/64) |
| KVi | Sau khi Render chạy bản mới: chạy `seed_demo.py --copy-case` lên bản trên mạng để có ca nghi vấn cao khi demo | |
| KVi | Sau khi deploy: thử lại `/on-thi` trên bản trên mạng (nộp đề đại số quan hệ, phụ thuộc hàm, điện thoại) | |
| KVi | Thêm đề đại số quan hệ vào dữ liệu mẫu (chế độ mock); xoá project Vercel cũ `sqljudge` | |
| KVi | Thêm luồng "giảng viên rà soát bài giống nhau" và luồng Ôn thi vào [danh sách kiểm tra](docs/kiem-tra-truoc-moc.md) và trình tự demo | [#39](https://github.com/khanh-vi/sqljudge/issues/39) |
| KVi | Chạy danh sách kiểm tra trên bản trên mạng, dùng làm trình tự demo | [#39](https://github.com/khanh-vi/sqljudge/issues/39) |
| Huy | (Chưa gấp, làm sau demo) Đăng ký: trùng email hoặc MSSV báo lỗi 500, thiếu kiểm tra độ dài và định dạng | [#77](https://github.com/khanh-vi/sqljudge/issues/77) |

## Phân công

| Người | Tính năng chính | Việc cần làm | Kiểm thử | File / thư mục chính |
| --- | --- | --- | --- | --- |
| KVi | Tích hợp, demo + ôn tập | Môi trường chạy trên máy bằng một lệnh (`docker compose up`: Postgres, SQL Server, server, giao diện) kèm hướng dẫn "Chạy trên máy"; dữ liệu demo (tài khoản mẫu, đề, một lớp học, một kỳ thi có sẵn bài nộp); trang đăng nhập / đăng ký; nối trang Luyện tập và Làm bài với server thật; danh sách kiểm tra từ đầu đến cuối chạy trước mỗi mốc và trước buổi demo 14/12; cùng Huy chốt định dạng đề T-SQL và viết thành tài liệu; viết 10 đề T-SQL (SELECT, JOIN, GROUP BY, truy vấn con, INSERT/UPDATE/DELETE) có test bẫy lỗi và duyệt 10 đề của Thịnh; review mọi PR bằng cách kéo nhánh về chạy thử; giữ bảng tiến độ trên GitHub; tổng hợp báo cáo | Người mới clone repo làm theo hướng dẫn chạy được trong một lệnh; lời giải mẫu của mọi đề chạy đúng trên SSMS và trên hệ thống; danh sách kiểm tra chạy trọn trên máy | `deploy/docker-compose.yml`, `scripts/` (dữ liệu demo), `frontend/src/services/data-provider.ts`, trang đăng nhập và `frontend/src/app/(portal)/problems/`, `docs/`, `.github/` |
| Huy | Chấm bài SQL Server | Chấm theo dữ liệu của từng đề thay cho bảng `Employees` viết cứng; cho phép chạy lời giải mẫu để tạo đáp án (trang soạn đề của Thịnh cần, xong trước 25/11); chấm nhiều bài cùng lúc (thay giới hạn 1 bài bằng vài kết nối song song); kiểm chứng dừng bài quá giờ, dọn schema tạm và cách ly giữa các bài trên Azure; mở chấm T-SQL cho sinh viên sau khi kiểm chứng xong; chạy được cả với SQL Server trong Docker trên máy (cùng code với Azure, chỉ khác chuỗi kết nối) để demo không phụ thuộc Azure; giữ service Render và Azure SQL: tạo database sandbox, đặt chuỗi kết nối, kiểm tra hạn mức miễn phí | Test với Azure SQL thật: đúng, sai, lỗi cú pháp, quá giờ, bài phá hoại (`xp_cmdshell`, `WHILE 1=1`, đụng bảng ngoài schema); thử nhiều bài nộp cùng lúc | `crates/fulgor-judge/src/sandbox/mssql.rs`, `crates/fulgor-ast/`, `backend/sqljudge-server/src/main.rs` (vòng lặp chấm), `backend/sqljudge-server/src/fixtures.rs` |
| Trí | Kỳ thi + lưu dữ liệu | Nền lưu dữ liệu xuống Postgres (Neon) trước 21/11: kết nối, chạy migration, lưu tài khoản, đề, bài nộp (phần chung cả nhóm dùng); sau 21/11 chuyển dữ liệu kỳ thi sang database; API tạo kỳ thi; bảng xếp hạng tính từ bài nộp thật, đóng băng; nối các trang kỳ thi và bảng xếp hạng trên giao diện với server thật; kiểm tra bản demo trên mạng sau mỗi lần merge (đăng nhập, nộp bài, kiểm thử lưu dữ liệu, kỳ thi, bảng xếp hạng) | Tắt rồi mở server, dữ liệu vẫn còn; bảng xếp hạng với khoảng 100 thí sinh; chạy trọn một kỳ thi ICPC và một kỳ thi IOI có đóng băng | `backend/sqljudge-server/src/state.rs` (thay bằng tầng database), `migrations/`, `backend/sqljudge-server/src/routes/contests.rs`, `frontend/src/app/(portal)/contests/`, `deploy/Dockerfile.server` |
| Thịnh | Lớp học | API lớp học và bài tập; tự chuyển dữ liệu lớp học sang database; bảng điểm và xuất CSV từ bài nộp thật; nối các trang lớp học và bảng điểm trên giao diện với server thật; trang soạn đề và testcase cho giáo viên (cả API lẫn giao diện); viết 10 đề T-SQL bằng chính trang soạn đề này | Test bảng điểm, nộp muộn, xuất CSV; chạy trọn luồng từ tạo lớp đến xuất điểm; 10 đề nhập qua trang soạn đề chấm đúng | `backend/sqljudge-server/src/routes/` (thêm `classes.rs`), `frontend/src/app/(portal)/classes/`, trang soạn đề mới trong `frontend/src/app/(portal)/problems/` |

Nếu Trí hoặc Thịnh chưa quen Rust: PR đầu tiên làm cùng Huy (Huy hướng dẫn và review, không viết thay), các PR sau tự làm theo mẫu đó.

Chỗ có thể đụng nhau:

- **Tầng lưu dữ liệu của Trí** là nền cho mọi người. Trước 21/11 Trí chỉ làm phần chung (kết nối, migration, tài khoản, đề, bài nộp) và merge sớm nhất có thể. Sau đó mỗi người tự chuyển dữ liệu của tính năng mình sang database: Trí làm kỳ thi, Thịnh làm lớp học. Trong lúc chờ, Thịnh viết API lớp học trên kho dữ liệu trong RAM hiện có.
- **Trang soạn đề cần bộ chấm:** để tạo đáp án, trang soạn đề phải chạy lời giải mẫu trên SQL Server. Huy làm phần này trước 25/11 để Thịnh không bị chờ.
- **Định dạng đề** do KVi và Huy chốt trước 18/11. KVi và Thịnh viết đề, Huy dùng cho bộ chấm, Thịnh dùng cho trang soạn đề, nên không ai tự đổi định dạng mà không báo nhóm. Nếu trang soạn đề chưa xong trước 1/12, Thịnh viết 10 đề thẳng theo định dạng file như KVi để không trễ mốc 5/12.
- **Chạy trên máy và chạy trên mạng:** KVi giữ `deploy/docker-compose.yml` (chạy trên máy, dùng SQL Server trong Docker). Bản trên mạng chia theo tài khoản, vì gói miễn phí của Render và Vercel không thêm thành viên được:
  - Render và Vercel đều tự deploy lại khi merge vào `main` của `khanh-vi/sqljudge`, nên không ai cần fork repo hay bấm deploy tay. Đưa code lên mạng = merge PR.
  - **Huy** giữ service Render và Azure SQL (tài khoản Huy): biến môi trường, chuỗi kết nối, xem log, restart, hạn mức miễn phí. Ai cần xem Azure thì Huy mời với vai trò *Reader*.
  - **KVi** giữ project Vercel (tài khoản KVi, chủ repo): `NEXT_PUBLIC_API_URL`, `NEXT_PUBLIC_API_MODE`, redeploy.
  - **Trí** kiểm tra bản trên mạng sau mỗi lần merge; cần đổi cấu hình thì nhắn Huy (Render, Azure) hoặc KVi (Vercel).
  - Không ai tạo thêm service Render thứ hai dùng chung database Neon và Azure (hai server sẽ cùng chạy migration và cùng lấy bài để chấm). Muốn chuyển service sang tài khoản khác thì tạm dừng service cũ trước, rồi đổi `NEXT_PUBLIC_API_URL` trên Vercel và `CORS_ALLOWED_ORIGINS` trên service mới.
  - Ai thêm biến môi trường mới thì cập nhật cả `deploy/.env.example` lẫn Render, và báo nhóm.
- **Mỗi người tự nối giao diện của tính năng mình với server thật:** KVi làm đăng nhập, Luyện tập, Làm bài; Trí làm kỳ thi và bảng xếp hạng; Thịnh làm lớp học và bảng điểm. `frontend/src/services/data-provider.ts` là file chung, ai thêm API mới thì thêm hàm tương ứng vào file này trong cùng PR.
- **`frontend/src/app/globals.css`** do KVi giữ phần style chung. Style riêng của tính năng thêm vào một khối có chú thích tên tính năng.

## Đã cắt khỏi đợt này

- Chấm MySQL và PostgreSQL. Giao diện đã ẩn hai lựa chọn này vì bộ chấm hiện chỉ chạy chúng bằng SQLite.
- Đổi và quên mật khẩu.
- Sơ đồ CSDL kéo thả. Giao diện vẫn có sơ đồ bảng với khoá chính và khoá ngoại.

## Lịch trình

| Thời gian | Người | Việc |
| --- | --- | --- |
| 16/11 – 18/11 | KVi, Huy | Chốt định dạng đề T-SQL |
| 16/11 – 21/11 | Huy | Chấm theo dữ liệu từng đề |
| 16/11 – 21/11 | Trí | Tầng lưu dữ liệu, phần chung (tài khoản, đề, bài nộp) |
| 16/11 – 21/11 | KVi | Môi trường chạy trên máy bằng một lệnh, trang đăng nhập / đăng ký, nối Luyện tập và Làm bài với server |
| 16/11 – 21/11 | Trí | Kiểm tra hạn mức miễn phí Azure SQL |
| 16/11 – 21/11 | Thịnh | API lớp học và bài tập (trên RAM) |
| **21/11** | Cả nhóm | **Demo nội bộ** |
| 21/11 – 25/11 | Huy | Chạy lời giải mẫu để tạo đáp án (cho trang soạn đề) |
| 21/11 – 28/11 | Huy | Chấm nhiều bài cùng lúc, kiểm chứng an toàn trên Azure, mở cho sinh viên |
| 21/11 – 28/11 | Trí | Chuyển dữ liệu kỳ thi sang database, API tạo kỳ thi, bảng xếp hạng từ bài nộp thật, nối các trang kỳ thi |
| 21/11 – 28/11 | Thịnh | Trang soạn đề (API và giao diện), chuyển dữ liệu lớp học sang database |
| 21/11 – 5/12 | KVi | 10 đề T-SQL, duyệt đề của Thịnh, dữ liệu demo |
| **28/11** | Cả nhóm | **Kiểm tra: chấm SQL Server đã mở cho sinh viên chưa** |
| 28/11 – 5/12 | Trí | Kiểm tra bản demo trên mạng, chạy trọn kỳ thi ICPC/IOI có đóng băng, thử tải bảng xếp hạng |
| 28/11 – 5/12 | Huy | Thử nhiều bài nộp cùng lúc, sửa lỗi bộ chấm |
| 1/12 – 5/12 | Huy | Tạo database Azure SQL (hoặc chốt demo bằng SQL Server trong Docker), nối vào Render, kiểm tra hạn mức miễn phí |
| 28/11 – 5/12 | Thịnh | Bảng điểm, CSV, nối các trang lớp học; 10 đề T-SQL nhập qua trang soạn đề |
| **5/12** | Cả nhóm | **Chốt tính năng** |
| 6/12 – 12/12 | Cả nhóm | Kiểm thử, sửa lỗi, viết báo cáo |
| 6/12 – 12/12 | KVi | Chạy thử demo trên máy theo [danh sách kiểm tra](docs/kiem-tra-truoc-moc.md) |
| **14/12** | Cả nhóm | **Demo cuối đợt** |

Trước mỗi mốc (21/11, 28/11, 5/12), KVi chạy danh sách kiểm tra từ đầu đến cuối trên máy mình. Việc nào chưa chạy được thì chưa tính là xong.

Ở buổi demo nội bộ 21/11, hệ thống phải chạy trên máy KVi bằng một lệnh, với server thật, không dùng dữ liệu mẫu:

1. Đăng nhập trên giao diện.
2. Mở một đề lấy từ database.
3. Nộp bài T-SQL bằng tài khoản admin và được chấm đúng trên dữ liệu của chính đề đó.
4. Tắt rồi mở lại server, bài nộp vẫn còn.

Phương án dự phòng: nếu tới 28/11 chấm SQL Server vẫn chưa đủ an toàn để mở cho sinh viên, bản demo 14/12 tạm chấm bằng SQLite (code đã chạy được) và ghi rõ trong báo cáo. Nếu tới 21/11 server mới vẫn chưa lưu được dữ liệu, cả nhóm họp lại để quyết định có quay về bản Django trong `legacy/django` cho mốc 14/12 không.

## Quy trình làm việc chung

Mọi thay đổi vào `main` đều qua PR có người review, không ai push thẳng lên `main`.

- **Branch:** mỗi việc một branch, đặt tên `<mảng>/<việc>` bằng tiếng Anh, ví dụ `judge/per-problem-datasets`, `contests/create-api`.
- **PR:** nhỏ, mỗi PR một việc; mô tả đã làm gì và cách kiểm tra. Mở draft sớm để cả nhóm thấy tiến độ.
- **Review:** KVi review mọi PR và kéo nhánh về chạy thử trên máy trước khi merge. Huy review thêm các PR đụng vào `crates/` hoặc luồng chấm bài. Thêm một thành viên khác review chéo để ai cũng hiểu code của người khác.
- **Test:** tính năng mới kèm test. CI phải xanh mới được merge (Rust: `cargo fmt`, `cargo clippy`, `cargo test`; giao diện: typecheck, build, `npm test`). Test cần Azure SQL thật thì để chạy tay, không chạy trong CI.
- **Thay đổi lớn:** đổi công nghệ, đổi cấu trúc thư mục hay đổi định dạng dữ liệu phải bàn với cả nhóm trước khi làm.
- **Bí mật:** chuỗi kết nối Azure và Neon, mật khẩu admin, `JWT_SECRET` chỉ đặt trong biến môi trường của Render và `.env` trên máy, không commit vào repo. Gửi `.env` cho nhau chỉ qua tin nhắn riêng, không gửi vào nhóm chat. Biến `NEXT_PUBLIC_*` trên Vercel lộ ra trình duyệt nên không đặt bí mật ở đó.
- **Giữ GitHub gọn gàng:** repo private ở gói Free nên không bật được branch protection. Không ai push thẳng hay `push --force` lên `main`; chỉ merge PR khi CI xanh và đã có người review. Mỗi việc trong bảng phân công tạo thành một GitHub Issue gán cho người phụ trách. KVi giữ bảng tiến độ (GitHub Project) với các cột Đang làm / Chờ review / Xong.

Còn chưa chốt:

- [ ] Hạn mức miễn phí của Azure SQL có đủ cho số lượt nộp của cả lớp không. Trí đã ước tính trong [azure-sql.md](docs/azure-sql.md). Database đã tạo và đang chạy cho bản trên mạng; còn chờ Huy đối chiếu với mức dùng thật trên Azure Portal.
