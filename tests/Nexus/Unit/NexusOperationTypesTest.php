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
use Temporal\Internal\Declaration\Prototype\NexusOperationPrototype;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Tests\Nexus\Fixtures\Service\IntersectionInputServiceInterface;
use Temporal\Tests\Nexus\Fixtures\Service\NullableInputServiceInterface;
use Temporal\Tests\Nexus\Fixtures\Service\UnionInputServiceInterface;
use Temporal\Tests\Nexus\Fixtures\Service\UnionOutputServiceInterface;
use Temporal\Tests\Nexus\Fixtures\Service\UntypedInputServiceInterface;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\UsesClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(NexusOperationPrototype::class)]
#[UsesClass(NexusServiceReader::class)]
#[UsesClass(NexusServicePrototype::class)]
final class NexusOperationTypesTest extends TestCase
{
    /**
     * @return iterable<string, array{class-string, array{string, bool, string, bool}}>
     */
    public static function operationTypeProvider(): iterable
    {
        yield 'nullable input and output' => [NullableInputServiceInterface::class, ['string', true, 'string', true]];
        yield 'union input' => [UnionInputServiceInterface::class, ['mixed', false, 'string', false]];
        yield 'union output' => [UnionOutputServiceInterface::class, ['string', false, 'mixed', false]];
        yield 'intersection input' => [IntersectionInputServiceInterface::class, ['mixed', false, 'string', false]];
        yield 'untyped input' => [UntypedInputServiceInterface::class, ['mixed', true, 'string', false]];
    }

    /**
     * @param class-string $class
     * @param array{string, bool, string, bool} $expected
     */
    #[DataProvider('operationTypeProvider')]
    public function testOperationTypes(string $class, array $expected): void
    {
        $operation = (new NexusServiceReader(new AttributeReader()))->fromClass($class)->getOperations()['operation'];

        self::assertSame($expected, [
            $operation->inputType->getName(),
            $operation->inputType->allowsNull(),
            $operation->outputType->getName(),
            $operation->outputType->allowsNull(),
        ]);
    }
}
