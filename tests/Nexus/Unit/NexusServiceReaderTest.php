<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit;

use Spiral\Attributes\AttributeReader;
use Temporal\DataConverter\Type;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\DiamondFinalInterface;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\EmptyService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidServiceDuplicateOperation;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidServiceNoAnnotation;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidServiceWithOperations;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidSubService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidSuperService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\OperationOverrideMismatchService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\ServiceWithPlainParentInterface;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\ValidServiceWithOperations;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\ServiceOnClass;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\UsesClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(NexusServiceReader::class)]
#[UsesClass(NexusServicePrototype::class)]
final class NexusServiceReaderTest extends TestCase
{
    /**
     * @return iterable<string, array{class-string, string}>
     */
    public static function invalidServiceProvider(): iterable
    {
        yield 'no service attribute' => [
            InvalidServiceNoAnnotation::class,
            \sprintf(
                'Nexus service contract %s must be an interface with the #[Service] attribute',
                InvalidServiceNoAnnotation::class,
            ),
        ];
        yield 'class instead of interface' => [
            ServiceOnClass::class,
            \sprintf(
                'Nexus service contract %s must be an interface with the #[Service] attribute',
                ServiceOnClass::class,
            ),
        ];
        yield 'sub service name mismatch' => [
            InvalidSubService::class,
            \sprintf(
                'Interface %s has a service attribute whose name (InvalidSuperService) does not match'
                . ' the expected name on the contract (InvalidSubService)',
                InvalidSuperService::class,
            ),
        ];
        yield 'invalid operations' => [
            InvalidServiceWithOperations::class,
            \sprintf(
                '2 operation(s) were invalid, reasons: twoParameterOperation on %1$s is invalid:'
                . ' Can have no more than one parameter, staticOperation on %1$s is invalid: Cannot be static',
                InvalidServiceWithOperations::class,
            ),
        ];
        yield 'duplicate operation name' => [
            InvalidServiceDuplicateOperation::class,
            "1 operation(s) were invalid, reasons: Multiple operations named 'duplicateWhenNameOverridden1'",
        ];
        yield 'no operations' => [EmptyService::class, 'No operations defined'];
        yield 'override with mismatching name' => [
            OperationOverrideMismatchService::class,
            \sprintf(
                '1 operation(s) were invalid, reasons: sharedMethod on %s mismatches against another operation'
                . ' of the same name/signature',
                OperationOverrideMismatchService::class,
            ),
        ];
    }

    /**
     * @param class-string $class
     */
    #[DataProvider('invalidServiceProvider')]
    public function testInvalidServiceIsRejected(string $class, string $message): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        self::reader()->fromClass($class);
    }

    public function testValidService(): void
    {
        $proto = self::reader()->fromClass(ValidServiceWithOperations::class);

        self::assertSame('ValidServiceWithOperations', $proto->getID());

        self::assertOperation($proto, 'superMethod',           input: 'void',   output: 'void');
        self::assertOperation($proto, 'superInterfaceOnly',    input: 'void',   output: 'void');
        self::assertOperation($proto, 'noParamNoReturn',       input: 'void',   output: 'void');
        self::assertOperation($proto, 'noParamSingleReturn',   input: 'void',   output: 'string');
        self::assertOperation($proto, 'singleParamNoReturn',   input: 'string', output: 'void');
        self::assertOperation($proto, 'singleParamSingleReturn', input: 'string', output: 'string');
        self::assertOperation($proto, 'custom-name',           input: 'void',   output: 'void');
    }

    public function testParentInterfaceWithoutServiceAttributeIsSkipped(): void
    {
        $proto = self::reader()->fromClass(ServiceWithPlainParentInterface::class);

        self::assertSame('ServiceWithPlainParentInterface', $proto->getID());
        self::assertArrayHasKey('ownOperation', $proto->getOperations());
        self::assertArrayHasKey('inheritedOperation', $proto->getOperations());
    }

    public function testDiamondInheritanceIsHandled(): void
    {
        $proto = self::reader()->fromClass(DiamondFinalInterface::class);

        self::assertSame('Diamond', $proto->getID());
        self::assertCount(1, $proto->getOperations());
        self::assertArrayHasKey('commonOp', $proto->getOperations());
    }

    private static function reader(): NexusServiceReader
    {
        return new NexusServiceReader(new AttributeReader());
    }

    private static function assertOperation(
        NexusServicePrototype $proto,
        string $name,
        string $input,
        string $output,
    ): void {
        $operations = $proto->getOperations();
        self::assertArrayHasKey($name, $operations);
        $op = $operations[$name];
        self::assertSame($name, $op->name);
        self::assertSame($input, self::typeName($op->inputType), "inputType for {$name}");
        self::assertSame($output, self::typeName($op->outputType), "outputType for {$name}");
    }

    private static function typeName(Type $type): string
    {
        $name = $type->getName();
        return $type->allowsNull() && !\in_array($name, ['mixed', 'void', 'null'], true)
            ? '?' . $name
            : $name;
    }
}
