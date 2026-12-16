<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use PHPUnit\Architecture\ArchitectureAsserts;
use PHPUnit\Framework\TestCase;
use Temporal\Nexus\Handler\Internal\HandlerInterface;
use Temporal\Nexus\Handler\Internal\MethodOperationHandler;
use Temporal\Nexus\Handler\Internal\ServiceDispatcher;
use Temporal\Nexus\Header;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\NexusClient;
use Temporal\Nexus\NexusOperationContext;

final class NexusDependencyTest extends TestCase
{
    protected array $excludedPaths = [
        'vendor',
        'tests',
    ];

    use ArchitectureAsserts;

    /** @var list<class-string> */
    private const EXEMPT = [
        HandlerInterface::class,
        MethodOperationHandler::class,
        ServiceDispatcher::class,
        Nexus::class,
        Header::class,
        NexusOperationContext::class,
        NexusClient::class,
    ];

    public function testPublicNexusNamespaceDoesNotDependOnInternalOrClient(): void
    {
        $violations = [];

        foreach ($this->layer() as $object) {
            if (!\str_starts_with($object->name, 'Temporal\\Nexus\\')) {
                continue;
            }
            if (\in_array($object->name, self::EXEMPT, true)) {
                continue;
            }

            foreach ($object->uses as $use) {
                if (\str_starts_with($use, 'Temporal\\Internal\\') || \str_starts_with($use, 'Temporal\\Client\\')) {
                    $violations[] = "{$object->name} -> {$use}";
                }
            }
        }

        self::assertSame([], $violations);
    }
}
