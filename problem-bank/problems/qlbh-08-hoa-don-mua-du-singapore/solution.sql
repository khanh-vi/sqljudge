SELECT hd.SOHD
FROM HOADON hd
WHERE EXISTS (
    SELECT 1 FROM SANPHAM sp WHERE sp.NUOCSX = 'Singapore'
)
AND NOT EXISTS (
    SELECT 1
    FROM SANPHAM sp
    WHERE sp.NUOCSX = 'Singapore'
      AND NOT EXISTS (
          SELECT 1
          FROM CTHD ct
          WHERE ct.SOHD = hd.SOHD AND ct.MASP = sp.MASP
      )
);
