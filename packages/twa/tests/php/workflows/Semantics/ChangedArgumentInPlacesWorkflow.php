<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentInPlacesWorkflow
{
    #[WorkflowMethod('ChangedArgumentInPlaces')]
    public function run()
    {
        $i = 1;
        $text = "{$this->id($i++)} {$this->id($i++)} $i";
        $list = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        $list[$this->id($i++)] = $this->id($i++);
        $sum = 1;
        $sum += $this->id($i++);
        $sum += $this->id($sum += 10);
        $pairs = [];
        foreach ($this->pair($i++, $i++) as $index => $value) {
            $pairs[] = $index + $this->id($value++) + $value;
        }
        switch ($this->id($i++)) {
            case $this->id($i++) - 1:
                $pairs[] = $i;
                break;
            default:
                $pairs[] = -$i;
        }
        $local = fn(int $left, int $right): int => $left * 10 + $right;
        $called = [$local($i++, $i++), $this->id($local($i++, $i)), $i];
        $named = [$this->pair(right: $i++, left: $i++), $i];
        $built = [\in_array($this->id($i++), [$i], true), \max($this->id($i++), $i), $i];
        [$a, $b] = $this->pair($i++, $i);
        $pushed = [$this->list($list[] = 5), \count($list)];
        $compared = [$this->id($i++) < $i, $this->id($i++) === $i - 1, $i + $this->id($i++)];
        try {
            throw new \RuntimeException($this->text($i++) . $i);
        } catch (\RuntimeException $error) {
            $message = $error->getMessage();
        }
        $slept = $this->id($i++);
        yield Workflow::timer($this->id($i++) + $i);
        $condition = 0;
        if ($this->id($i++) > 1000) {
            $condition = 1;
        } elseif ($this->id($i++) > 1) {
            $condition = $i;
        }
        for ($n = 0; $this->id($n++) < 3;) {
            $condition += $this->id($n);
        }

        return [$text, $list, $sum, $pairs, $called, $named, $built, $a, $b, $pushed, $compared, $message, $slept, $condition, $i];
    }

    private function id(int $value): int
    {
        return $value;
    }

    private function list(int $value): array
    {
        return [$value];
    }

    private function pair(int $left, int $right): array
    {
        return [$left, $right];
    }

    private function text(int $value): string
    {
        return "at $value ";
    }
}
