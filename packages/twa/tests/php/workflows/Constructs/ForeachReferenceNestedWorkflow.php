<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachReferenceNestedWorkflow
{
    #[WorkflowMethod('ForeachReferenceNested')]
    public function run()
    {
        $r = [];
        foreach ([[1, 2], [3, 4, 5]] as $list) {
            $r[] = $this->double($list);
        }
        $rows = [['n' => [1, 2]], ['n' => [3]], ['n' => []]];
        foreach ($rows as $i => &$row) {
            if ($i === 1) {
                $row = ['n' => [7]];
                continue;
            }
            $row['n'][] = 9;
        }
        unset($row);
        $r[] = $rows;
        $empty = [];
        foreach ($empty as &$e) {
            $e = 1;
        }
        unset($e);
        $left = [1, 2];
        foreach ($left as &$a) {
            $right = [10, 20];
            foreach ($right as &$b) {
                $b += $a;
            }
            unset($b);
            $a = $right;
        }
        unset($a);
        $r[] = $left;
        yield Workflow::timer(1);

        return $r;
    }

    private function double(array $list): array
    {
        foreach ($list as &$item) {
            $item *= 2;
        }
        unset($item);

        return $list;
    }
}
