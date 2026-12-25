<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('ChangedArgument')]
    public function run()
    {
        $i = 1;
        $own = [$this->id($i++), $i];
        $beside = [$i, $this->id($i++), $i, $this->id(++$i)];
        $static = self::double($i++) + $i;
        $size = new Weighing();
        $other = [$size->add($i++), $size->add($i++), $i];
        $nested = [$this->id($this->id($i++)), $i];
        $assigned = [$this->id($x = 5), $x];
        if ($this->isPositive($y = 6)) {
            $assigned[] = $y;
        }
        $property = [$this->id($this->total = 7), $this->total, $this->id($this->total += 2), $this->total];

        return [$own, $beside, $static, $other, $nested, $assigned, $property, $i];
    }

    private static function double(int $value): int
    {
        return $value * 2;
    }

    private function id(int $value): int
    {
        return $value;
    }

    private function isPositive(int $value): bool
    {
        return $value > 0;
    }
}
