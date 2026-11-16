# SQL Judge Frontend (Next.js 15 + Monaco)

Giao diện web của SQL Judge, viết bằng Next.js 15 (App Router) và Monaco Editor. Giao diện giữ hệ thiết kế của bản Django cũ: font Be Vietnam Pro, màu nhấn xanh ngọc, trang làm bài hai cột kiểu LeetCode, mặc định nền sáng (nút mặt trời/mặt trăng để chuyển tối).

## Chạy thử

```bash
npm ci
npm run dev        # http://localhost:3000, dùng dữ liệu mẫu trong src/fixtures
npm test           # bộ kiểm tra data provider và dữ liệu mẫu
npm run build      # kiểm tra build production
```

Đặt `NEXT_PUBLIC_API_MODE=live` (và `NEXT_PUBLIC_AXUM_URL`, mặc định `http://localhost:8080`) để gọi server Rust thay cho dữ liệu mẫu.

## Cấu trúc

- `src/app/globals.css`: toàn bộ hệ thiết kế (màu, font, bảng, nút…). Không dùng Tailwind.
- `src/app/(portal)/`: các trang (luyện tập, làm bài, kỳ thi, bảng xếp hạng, lớp học, bài nộp, thành viên, quản trị).
- `src/components/`: thanh trên cùng, editor SQL, bảng kết quả, thẻ kỳ thi…
- `src/lib/ui.ts`: nhãn tiếng Việt, định dạng ngày giờ (múi giờ Asia/Ho_Chi_Minh), trạng thái kỳ thi, vai trò.
- `src/services/data-provider.ts`: lớp dữ liệu, chọn giữa dữ liệu mẫu và API thật.

Ở chế độ dữ liệu mẫu, menu tài khoản có mục "Xem thử với vai trò" để chuyển giữa học sinh, giáo viên và quản trị.
