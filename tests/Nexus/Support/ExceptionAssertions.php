<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Support;

use PHPUnit\Framework\Assert;

trait ExceptionAssertions
{
    /**
     * @template T of \Throwable
     * @param class-string<T> $expected
     * @return T
     */
    protected static function assertThrown(string $expected, callable $action): \Throwable
    {
        try {
            $action();
        } catch (\Throwable $e) {
            Assert::assertInstanceOf($expected, $e);
            return $e;
        }

        Assert::fail("Expected {$expected} but nothing was thrown");
    }
}
