<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use Temporal\Nexus\Handler\MethodCanceller;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Internal\Nexus\NexusInvocationRegistry;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;

#[CoversClass(NexusInvocationRegistry::class)]
final class NexusInvocationRegistryTestCase extends AbstractUnit
{
    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
    }

    public function testUnknownIdIsAbsentAndUnregisterIsNoOp(): void
    {
        $registry = new NexusInvocationRegistry();

        $registry->unregister(42);

        self::assertNull($registry->get(42));
    }

    public function testEntriesAreIsolatedByKey(): void
    {
        $registry = new NexusInvocationRegistry();
        $a = new MethodCanceller($this->env);
        $b = new MethodCanceller($this->env);
        $registry->register(1, $a);
        $registry->register(2, $b);

        self::assertSame($a, $registry->get(1));
        self::assertSame($b, $registry->get(2));
    }

    public function testUnregisterRemovesEntry(): void
    {
        $registry = new NexusInvocationRegistry();
        $registry->register(5, new MethodCanceller($this->env));

        $registry->unregister(5);

        self::assertNull($registry->get(5));
    }
}
