  #!/usr/bin/env python3
  import os, sys
  here = os.path.dirname(os.path.abspath(__file__))
  real = os.path.join(here, "scripts", "notify.py")
  os.execv(sys.executable, [sys.executable, real] + sys.argv[1:])
  EOF