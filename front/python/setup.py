import os

from setuptools import setup
from setuptools.dist import Distribution

try:
    from setuptools.command.bdist_wheel import bdist_wheel
except ImportError:
    from wheel.bdist_wheel import bdist_wheel


class BinaryDistribution(Distribution):
    def has_ext_modules(self):
        return True


class PlainBinaryWheel(bdist_wheel):
    # The wheel bundles a C library loaded through ctypes, not a CPython extension, so it is not tied to an interpreter ABI.
    def get_tag(self):
        _, _, plat = super().get_tag()
        # VOO_PLAT (for example manylinux_2_28_x86_64) overrides the platform tag of a wheel built against an old glibc.
        return "py3", "none", os.environ.get("VOO_PLAT", plat)


setup(distclass=BinaryDistribution, cmdclass={"bdist_wheel": PlainBinaryWheel})
