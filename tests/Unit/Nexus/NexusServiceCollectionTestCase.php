<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\UsesClass;
use Spiral\Attributes\AttributeReader;
use Temporal\Internal\Declaration\Prototype\NexusServiceCollection;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Tests\Unit\AbstractUnit;

#[Service(name: 'Dup')]
interface DupAlphaInterface
{
    #[Operation]
    public function op(string $in): string;
}

#[Service(name: 'Dup')]
interface DupBetaInterface
{
    #[Operation]
    public function op(string $in): string;
}

#[ServiceHandler(DupAlphaInterface::class)]
class DupAlphaImpl implements DupAlphaInterface
{
    public function op(string $in): string
    {
        return "alpha:{$in}";
    }
}

#[ServiceHandler(DupBetaInterface::class)]
class DupBetaImpl implements DupBetaInterface
{
    public function op(string $in): string
    {
        return "beta:{$in}";
    }
}

#[Service(name: 'CollectionSolo')]
interface CollectionSoloInterface
{
    #[Operation]
    public function op(string $in): string;
}

#[ServiceHandler(CollectionSoloInterface::class)]
class CollectionSoloImpl implements CollectionSoloInterface
{
    public function op(string $in): string
    {
        return "solo:{$in}";
    }
}

#[CoversClass(NexusServiceCollection::class)]
#[UsesClass(NexusServicePrototype::class)]
#[UsesClass(NexusServiceReader::class)]
final class NexusServiceCollectionTestCase extends AbstractUnit
{
    public function testEmptyRepository(): void
    {
        $repo = new NexusServiceCollection();

        self::assertCount(0, $repo);
    }

    public function testRejectsDuplicateServiceName(): void
    {
        $repo = new NexusServiceCollection();
        $repo->add(self::buildPrototype(new DupAlphaImpl()));

        $this->expectException(\OutOfBoundsException::class);
        $this->expectExceptionMessage('Entry with same identifier "Dup" already has been registered');
        $repo->add(self::buildPrototype(new DupBetaImpl()));
    }

    public function testIteratesItemsInInsertionOrder(): void
    {
        $repo = new NexusServiceCollection();

        $alpha = self::buildPrototype(new DupAlphaImpl());
        $solo = self::buildPrototype(new CollectionSoloImpl());

        $repo->add($alpha);
        $repo->add($solo);

        self::assertCount(2, $repo);
        $items = \array_values(\iterator_to_array($repo));
        self::assertSame($alpha, $items[0]);
        self::assertSame($solo, $items[1]);
    }

    private static function buildPrototype(object $instance): NexusServicePrototype
    {
        $reader = new NexusServiceReader(new AttributeReader());
        return $reader->fromHandler($instance::class)->withInstance($instance);
    }
}
