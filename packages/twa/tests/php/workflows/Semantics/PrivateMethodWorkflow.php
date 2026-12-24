<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

trait MeterReport
{
    public function throughTrait(): int
    {
        return $this->unit();
    }
}

class Meter
{
    use MeterReport;

    public function direct(): int
    {
        return $this->unit();
    }

    public function throughStatic(): int
    {
        return self::label();
    }

    public function throughClosure(): int
    {
        $read = fn() => $this->unit();

        return $read();
    }

    public function throughCallable(): int
    {
        return array_map([$this, 'unitOf'], [1])[0];
    }

    private function unit(): int
    {
        return 1;
    }

    private function unitOf(int $count): int
    {
        return $count;
    }

    private static function label(): int
    {
        return 1;
    }
}

final class LargeMeter extends Meter
{
    public function own(): int
    {
        return $this->unit();
    }

    private function unit(): int
    {
        return 2;
    }

    private function unitOf(int $count): int
    {
        return $count + 1;
    }

    private static function label(): int
    {
        return 2;
    }
}

#[WorkflowInterface]
final class PrivateMethodWorkflow
{
    #[WorkflowMethod]
    public function run(string $call)
    {
        $meter = new LargeMeter();

        return match ($call) {
            'direct' => $meter->direct(),
            'static' => $meter->throughStatic(),
            'trait' => $meter->throughTrait(),
            'closure' => $meter->throughClosure(),
            'callable' => $meter->throughCallable(),
            'own' => $meter->own(),
        };
    }
}
