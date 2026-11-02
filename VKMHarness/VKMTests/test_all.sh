echo "[+] Testing Mouse Actions..."
sudo ./vdev move 100 100
sudo ./vdev rel 50 50
sudo ./vdev hover 400 400
sudo ./vdev click 1
sudo ./vdev dclick 1
sudo ./vdev hold 1
sudo ./vdev release 1
sudo ./vdev drag 100 100 500 500
sudo ./vdev scroll -10
sudo ./vdev hscroll 5

echo "[+] Testing Keyboard Actions..."
sudo ./vdev type "Testing 123! @#$"
sudo ./vdev key 28                       # Enter
sudo ./vdev combo2 29 30                 # Ctrl + A
sudo ./vdev combo3 29 56 20              # Ctrl + Alt + T