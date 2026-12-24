<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

trait BoxSize
{
    public static function traitSize(): int
    {
        return static::SIZE;
    }

    public static function throughTrait(): int
    {
        return self::traitSize();
    }
}

class Box
{
    use BoxSize;

    const SIZE = 1;

    public static function size(): int
    {
        return static::SIZE;
    }

    public static function throughSelf(): int
    {
        return self::size();
    }

    public function throughParent(): int
    {
        return $this->ownSize();
    }

    public function ownSize(): int
    {
        return static::SIZE;
    }

    public static function throughCallable(): array
    {
        return array_map([self::class, 'sizeOf'], [1]);
    }

    public function throughObjectCallable(): array
    {
        return array_map([self::class, 'sizeOf'], [1]);
    }

    public static function sizeOf(int $count): int
    {
        return static::SIZE;
    }
}

final class LargeBox extends Box
{
    const SIZE = 2;

    public function throughParent(): int
    {
        return parent::ownSize();
    }

    public function throughName(): int
    {
        return Box::ownSize();
    }
}

#[WorkflowInterface]
final class LateStaticWorkflow
{
    #[WorkflowMethod]
    public function run(string $call)
    {
        $size = match ($call) {
            'self' => LargeBox::throughSelf(),
            'parent' => (new LargeBox())->throughParent(),
            'named parent' => (new LargeBox())->throughName(),
            'trait' => LargeBox::throughTrait(),
            'callable' => LargeBox::throughCallable()[0],
            'callable of an object' => (new LargeBox())->throughObjectCallable()[0],
        };
        if ($size === 2) {
            yield Shop::activities()->ship();
        }
    }
}
