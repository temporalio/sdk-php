<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\Internal\Declaration\Instantiator\NexusServiceInstantiator;
use Temporal\Internal\Declaration\NexusServiceInstance;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Handler\Internal\MethodOperationHandler;
use Temporal\Tests\Nexus\Fixtures\ServiceImplInstance\ChildInheritingHandler;
use Temporal\Tests\Nexus\Fixtures\ServiceImplInstance\ServiceAsClass;
use Temporal\Tests\Nexus\Fixtures\ServiceImplInstance\ServiceWithExtraNonOperationMethod;
use Temporal\Tests\Nexus\Support\BindNexusService;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\UsesClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(NexusServiceInstantiator::class)]
#[CoversClass(NexusServiceInstance::class)]
#[CoversClass(MethodOperationHandler::class)]
#[UsesClass(NexusServiceReader::class)]
#[UsesClass(NexusServicePrototype::class)]
final class NexusServiceInstantiatorTest extends TestCase
{
    use BindNexusService;

    public function testServiceAttributeOnClassIsAccepted(): void
    {
        $instance = self::bindNexusService(new ServiceAsClass());

        self::assertSame(['classOperation'], \array_keys($instance->operationHandlers));
    }

    public function testInheritedHandlerIsDiscovered(): void
    {
        $instance = self::bindNexusService(new ChildInheritingHandler());

        self::assertSame(['operation'], \array_keys($instance->operationHandlers));
    }

    public function testServiceWithExtraNonOperationMethodIsAccepted(): void
    {
        $instance = self::bindNexusService(new ServiceWithExtraNonOperationMethod());

        self::assertSame(['operation'], \array_keys($instance->operationHandlers));
    }
}
