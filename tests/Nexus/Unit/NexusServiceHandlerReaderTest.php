<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Spiral\Attributes\AttributeReader;
use Temporal\Client\WorkflowOptions;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;
use Temporal\Tests\Nexus\Fixtures\ServiceHandler\ExternalJobHandler;

#[Service(name: 'contract')]
interface ReaderContract
{
    #[Operation(name: 'wire-name')]
    public function operation(string $input): string;
}

#[ServiceHandler(ReaderContract::class)]
final class SyncReaderHandler
{
    public function operation(string $input): string
    {
        return $input;
    }

    public function helper(): void {}
}

#[ServiceHandler(ReaderContract::class)]
final class StartResultReaderHandler
{
    public function operation(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(self::class, WorkflowOptions::new(), $input);
    }
}

#[ServiceHandler(ReaderContract::class)]
final class ManualReaderHandler
{
    public function operation(): ExternalJobHandler
    {
        return new ExternalJobHandler();
    }
}

final class NoAttributeReaderHandler
{
    public function operation(string $input): string
    {
        return $input;
    }
}

#[ServiceHandler(NoAttributeReaderHandler::class)]
final class NotAContractReaderHandler {}

#[ServiceHandler(ReaderContract::class)]
final class MissingMethodReaderHandler {}

#[ServiceHandler(ReaderContract::class)]
final class NonPublicReaderHandler
{
    protected function operation(string $input): string
    {
        return $input;
    }
}

#[ServiceHandler(ReaderContract::class)]
final class StaticReaderHandler
{
    public static function operation(string $input): string
    {
        return $input;
    }
}

#[ServiceHandler(ReaderContract::class)]
final class WrongInputReaderHandler
{
    public function operation(?int $input): string
    {
        return (string) $input;
    }
}

#[ServiceHandler(ReaderContract::class)]
final class MissingInputReaderHandler
{
    public function operation(NexusClient $client): OperationStartResult
    {
        return $client->startWorkflow(self::class, WorkflowOptions::new());
    }
}

#[ServiceHandler(ReaderContract::class)]
final class TwoInputsReaderHandler
{
    public function operation(string $input, string $extra): string
    {
        return $input . $extra;
    }
}

#[ServiceHandler(ReaderContract::class)]
final class WrongOutputReaderHandler
{
    public function operation(string $input): int
    {
        return \strlen($input);
    }
}

#[ServiceHandler(ReaderContract::class)]
final class NullableStartResultReaderHandler
{
    public function operation(string $input): ?OperationStartResult
    {
        return null;
    }
}

#[ServiceHandler(ReaderContract::class)]
final class ManualWithParametersReaderHandler
{
    public function operation(string $input): OperationHandlerInterface
    {
        return new ExternalJobHandler();
    }
}

#[CoversClass(NexusServiceReader::class)]
final class NexusServiceHandlerReaderTest extends TestCase
{
    /**
     * @return iterable<string, array{class-string}>
     */
    public static function validHandlers(): iterable
    {
        yield 'sync' => [SyncReaderHandler::class];
        yield 'start result' => [StartResultReaderHandler::class];
        yield 'manual' => [ManualReaderHandler::class];
    }

    /**
     * @param class-string $handler
     */
    #[DataProvider('validHandlers')]
    public function testOperationTypesComeFromTheContract(string $handler): void
    {
        $prototype = self::read($handler);

        self::assertSame('contract', $prototype->getID());
        self::assertSame($handler, $prototype->getClass()->getName());
        self::assertSame(['wire-name'], \array_keys($prototype->getOperations()));
        $operation = $prototype->getOperations()['wire-name'];
        self::assertSame($handler, $operation->handler->getDeclaringClass()->getName());
        self::assertSame('string', $operation->inputType->getName());
        self::assertSame('string', $operation->outputType->getName());
    }

    /**
     * @return iterable<string, array{class-string, string}>
     */
    public static function mismatchedHandlers(): iterable
    {
        yield 'missing method' => [MissingMethodReaderHandler::class, 'method operation() is missing'];
        yield 'non-public method' => [
            NonPublicReaderHandler::class,
            'method operation() must be public, non-static and non-abstract',
        ];
        yield 'static method' => [
            StaticReaderHandler::class,
            'method operation() must be public, non-static and non-abstract',
        ];
        yield 'wrong input' => [
            WrongInputReaderHandler::class,
            'method operation() has the input type ?int, the contract has string',
        ];
        yield 'missing input' => [
            MissingInputReaderHandler::class,
            'method operation() has the input type void, the contract has string',
        ];
        yield 'two inputs' => [TwoInputsReaderHandler::class, 'method operation() must have no more than one input'];
        yield 'wrong output' => [
            WrongOutputReaderHandler::class,
            'method operation() has the return type int, the contract has string',
        ];
        yield 'nullable start result' => [
            NullableStartResultReaderHandler::class,
            'method operation() has the return type ?Temporal\Nexus\Handler\OperationStartResult, the contract has string',
        ];
        yield 'manual handler with parameters' => [
            ManualWithParametersReaderHandler::class,
            'method operation() returns an operation handler and must have no parameters',
        ];
    }

    /**
     * @param class-string $handler
     */
    #[DataProvider('mismatchedHandlers')]
    public function testHandlerThatDoesNotMatchTheContractIsRejected(string $handler, string $reason): void
    {
        $this->expectExceptionObject(new InvalidArgumentException(\sprintf(
            'Nexus service handler %s does not match the contract %s: %s',
            $handler,
            ReaderContract::class,
            $reason,
        )));

        self::read($handler);
    }

    public function testHandlerWithoutAttributeIsRejected(): void
    {
        $this->expectExceptionObject(new InvalidArgumentException(
            'Missing #[ServiceHandler] attribute on ' . NoAttributeReaderHandler::class,
        ));

        self::read(NoAttributeReaderHandler::class);
    }

    public function testHandlerOfNonContractIsRejected(): void
    {
        $this->expectExceptionObject(new InvalidArgumentException(\sprintf(
            'Nexus service contract %s must be an interface with the #[Service] attribute',
            NoAttributeReaderHandler::class,
        )));

        self::read(NotAContractReaderHandler::class);
    }

    /**
     * @param class-string $handler
     */
    private static function read(string $handler): NexusServicePrototype
    {
        return (new NexusServiceReader(new AttributeReader()))->fromHandler($handler);
    }
}
