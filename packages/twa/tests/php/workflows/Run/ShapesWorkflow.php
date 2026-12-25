<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShapesWorkflow
{
    private ?Basket $basket = null;

    #[WorkflowMethod('Shapes')]
    public function run()
    {
        $this->basket = new Basket('Ann', ['apple', 'pear']);

        return ['owner' => 'Ann', 'items' => ['apple', 'pear'], 'totals' => ['sum' => 3], 'basket' => $this->basket];
    }
}
