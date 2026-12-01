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
use Temporal\Nexus\Attribute\AsyncOperation;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\WorkflowHandle;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\AmbiguousServiceAlpha;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\AmbiguousServiceBeta;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\AmbiguousServiceImpl;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\DiamondFinalInterface;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\EmptyService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\FactoryWithParametersService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidAsyncReturnTypeService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidServiceDuplicateOperation;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidServiceNoAnnotation;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidServiceWithOperations;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidSubService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\InvalidSuperService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\NonPublicOperationService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\NullableAsyncReturnTypeService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\OperationOverrideMismatchService;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\ServiceWithPlainParentInterface;
use Temporal\Tests\Nexus\Fixtures\ServiceDefinition\ValidServiceWithOperations;
use Temporal\Tests\Nexus\Fixtures\ServiceHandler\ManualTokenService;
use Temporal\Tests\Nexus\Fixtures\ServiceImplInstance\ServiceAsClass;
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
            \sprintf('Missing #[Service] attribute on %s or any implemented interface', InvalidServiceNoAnnotation::class),
        ];
        yield 'multiple service interfaces' => [
            AmbiguousServiceImpl::class,
            \sprintf(
                '%s implements multiple #[Service] types (%s, %s); ambiguous',
                AmbiguousServiceImpl::class,
                AmbiguousServiceAlpha::class,
                AmbiguousServiceBeta::class,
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
        yield 'non-public operation' => [
            NonPublicOperationService::class,
            \sprintf(
                '1 operation(s) were invalid, reasons: hiddenOperation on %s is invalid: Must be public',
                NonPublicOperationService::class,
            ),
        ];
        yield 'duplicate operation name' => [
            InvalidServiceDuplicateOperation::class,
            "1 operation(s) were invalid, reasons: Multiple operations named 'duplicateWhenNameOverridden1'",
        ];
        yield 'async operation with invalid return type' => [
            InvalidAsyncReturnTypeService::class,
            self::invalidAsyncReturnMessage(InvalidAsyncReturnTypeService::class, 'badReturn'),
        ];
        yield 'async operation with nullable return type' => [
            NullableAsyncReturnTypeService::class,
            self::invalidAsyncReturnMessage(NullableAsyncReturnTypeService::class, 'badNullableReturn'),
        ];
        yield 'handler factory with parameters' => [
            FactoryWithParametersService::class,
            \sprintf(
                '1 operation(s) were invalid, reasons: badFactory on %s is invalid: Operation handler factory'
                . ' must declare no parameters; the input arrives in OperationHandlerInterface::start()',
                FactoryWithParametersService::class,
            ),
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

    public function testServiceAttributeOnClassIsAccepted(): void
    {
        $proto = self::reader()->fromClass(ServiceAsClass::class);

        self::assertSame('ServiceAsClass', $proto->getID());
        self::assertCount(1, $proto->getOperations());
        self::assertOperation($proto, 'classOperation', input: 'string', output: 'string');
    }

    public function testAsyncOperationWithHandlerFactoryIsAccepted(): void
    {
        $operations = self::reader()->fromClass(ManualTokenService::class)->getOperations();

        self::assertTrue($operations['startExternal']->async);
        self::assertTrue($operations['startUncancellable']->async);
        self::assertSame('string', $operations['startExternal']->inputType->getName());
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

    private static function invalidAsyncReturnMessage(string $class, string $method): string
    {
        return \sprintf(
            '1 operation(s) were invalid, reasons: %2$s on %1$s is invalid: #[%3$s] method %1$s::%2$s()'
            . ' must declare a `%4$s` return type or return an `%5$s` implementation',
            $class,
            $method,
            AsyncOperation::class,
            WorkflowHandle::class,
            OperationHandlerInterface::class,
        );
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
