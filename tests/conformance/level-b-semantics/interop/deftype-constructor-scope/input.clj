(ns onefiles)
(deftype File [a b])
(prn (.getName (.getClass (File. 1 2))))

(ns twofiles)
(deftype File [a])
(prn (.getName (.getClass (File. 3))))

(ns hostfiles (:import java.io.File))
(prn (.getName (File. "local.txt")))

(ns importedfiles (:import [onefiles File]))
(prn (.getName (.getClass (File. 1 2)))
     (.getName (.getClass (twofiles.File. 3))))
