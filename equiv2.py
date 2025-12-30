# This is just a stupid substitute for a condition without user-facing effects
# Because the condition doesn't have visible side effects, and because the if
# and else blocks can be shown to be equivalent, this entire if-else is
# provably equivalent to the if block, which is equivalent to equiv1.py, so
# this entire file is equivalent to that one
if int:
    print(input())
    x=5
    x=10
    x=11
else:
    x=5
    x=10
    x=11
    print(input())
