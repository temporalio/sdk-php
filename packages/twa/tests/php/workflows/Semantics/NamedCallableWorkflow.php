<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Lamp
{
    protected const LIGHT = 1;

    public static function light(int $count): int
    {
        return static::LIGHT;
    }
}

final class BrightLamp extends Lamp
{
    protected const LIGHT = 2;

    public function ofObject(): array
    {
        return array_map([Lamp::class, 'light'], [1]);
    }

    public static function ofClass(): array
    {
        return array_map([Lamp::class, 'light'], [1]);
    }
}

#[WorkflowInterface]
final class NamedCallableWorkflow
{
    #[WorkflowMethod]
    public function run(bool $isObject)
    {
        return $isObject ? (new BrightLamp())->ofObject() : BrightLamp::ofClass();
    }
}
