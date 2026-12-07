# Bằng chứng giao diện sửa lịch gửi

Hai ảnh được chụp từ renderer eframe/egui chạy thật với dữ liệu giả, hoàn toàn offline. Không dùng tài khoản Zalo thật hoặc gửi tin nhắn ra ngoài.

- `synthetic-offline-schedule-before.png`: đang mở chat A và sửa lịch của B, nhưng hộp thoại hiển thị người nhận A.
- `synthetic-offline-schedule-after.png`: cùng tình huống, hộp thoại hiển thị đúng người nhận B.

Ảnh được tạo trên nền `main@5655fec` bằng bản sao nguồn có fixture riêng. Bản sửa sau đó được tích hợp với `main@97f6707`; phần chọn người nhận trong hộp thoại giữ cùng logic đã chụp.

Kiểm thử hồi quy tương ứng nằm trong `tests/modal_interaction_regressions.rs`. Các ảnh xác nhận nội dung hiển thị; chúng không xác nhận gửi lịch thành công trên dịch vụ Zalo thật.
