<?php

namespace Temporal\Tests\Unit\Common;

use Temporal\Common\SdkVersion;

class SdkVersionTestCase
{
    #[\Testo\Data\DataProvider('versionProvider')]
    #[\Testo\Test]
    public function testVersionRegx(string $version, string $matched): void
    {
        $result = preg_match(SdkVersion::VERSION_REGX, $version, $matches);
        if ($matched === '') {
            \Testo\Assert::notSame($result, 1);
        } else {
            \Testo\Assert::equals($matches[1], $matched);
        }
    }

    public static function versionProvider(): iterable
    {
        return [
            ['1.2.3.0', '1.2.3'],
            ['1.2.3', '1.2.3'],
            ['1.2.3-x-dev', '1.2.3-x-dev'],
            ['1.2.3-beta', '1.2.3-beta'],
            ['1.2.3-beta-1', '1.2.3-beta-1'],
            ['1.2.3-beta.1', '1.2.3-beta.1'],
            ['1.2.3-valhalla', '1.2.3-valhalla'],
            ['dev-master', ''],
            ['1.foo', ''],
            ['feature/interceptors', ''],
        ];
    }
}
