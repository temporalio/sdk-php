<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachReferenceWorkflow
{
    #[WorkflowMethod('ForeachReference')]
    public function run(int $limit)
    {
        $items = [3 => 1, 5 => 2, 8 => 3];
        foreach ($items as $key => &$item) {
            if ($item === 3) {
                break;
            }
            $item *= $key;
            yield Workflow::timer($item);
        }
        unset($item);
        $rows = [['price' => 1], ['price' => $limit]];
        foreach ($rows as &$row) {
            $row['total'] = $row['price'] * 2;
        }
        unset($row);

        return [$items, $rows, $key];
    }
}
