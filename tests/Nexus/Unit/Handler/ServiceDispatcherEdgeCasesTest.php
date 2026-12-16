<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\DataConverter\DataConverter;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Handler\Internal\ServiceDispatcher;
use Temporal\Tests\Nexus\Fixtures\ServiceHandler\VoidService;
use Temporal\Tests\Nexus\Support\BindNexusService;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(ServiceDispatcher::class)]
final class ServiceDispatcherEdgeCasesTest extends TestCase
{
    use BindNexusService;

    public function testNoInstancesThrows(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('No service instances defined');
        ServiceDispatcher::create(
            dataConverter: DataConverter::createDefault(),
            instances: [],
        );
    }

    public function testDuplicateServiceNames(): void
    {
        $instance = self::bindNexusService(new VoidService());

        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage("Multiple instances registered for service name 'VoidServiceInterface'");
        ServiceDispatcher::create(
            dataConverter: DataConverter::createDefault(),
            instances: [$instance, $instance],
        );
    }
}
