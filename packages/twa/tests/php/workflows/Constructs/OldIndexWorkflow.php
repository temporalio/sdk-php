<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OldIndexWorkflow
{
    private OldIndexHolder $holder;

    private array $rows = [5, 6, 7, 8, 9];

    public function __construct()
    {
        $this->holder = new OldIndexHolder();
        $i = 0;
        foreach ([1, 2] as $round) {
            $this->holder->grid[$i++][$i++] = $this->rows[$i];
            $this->holder->names[$this->label($i)] = $this->rows[$i - 1] + $i;
            $this->holder->count = $this->holder->count + $this->rows[$i - 1];
        }
    }

    #[WorkflowMethod('OldIndex')]
    public function run()
    {
        yield Workflow::timer(1);
        $rows = [1, 2];
        $all = [];
        $n = 0;
        $pair = function (int $a, int $b, int ...$more) use (&$n, $rows): array {
            ++$n;

            return [$a, $b, $n, $rows[0], ...$more];
        };
        $named = static fn(int $a, int $b, string $c = 'c'): array => [$a, $b, $c];
        for ($i = 0; $i < 2; ++$i) {
            $all[] = $pair($n++, $rows[$i], $n++);
            $all[] = $named(b: $rows[$i], a: $n);
            $all[] = $pair(...[$rows[$i], $n]);
            $all[] = $this->label($n) . $this->text($rows[$i], $this->label($i));
        }

        return [$this->holder->grid, $this->holder->names, $this->holder->count, $all];
    }

    private function label(int $n): string
    {
        return "n$n";
    }

    private function text(int $n, string $label): string
    {
        return $label . $n;
    }
}

final class OldIndexHolder
{
    public array $grid = [];

    public array $names = [];

    public int $count = 0;
}
