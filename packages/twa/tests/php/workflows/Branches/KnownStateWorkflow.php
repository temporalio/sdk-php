<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownStateWorkflow
{
    private $order = null;

    private $count = 0;

    private $label = 'open';

    #[SignalMethod]
    public function replace()
    {
        $this->order = yield Shop::activities()->order();
        $this->count = yield Shop::activities()->order();
        $this->label = yield Shop::activities()->order();
    }

    #[WorkflowMethod]
    public function run(string $form)
    {
        $shop = Shop::activities();
        $isTrue = match ($form) {
            'truth' => (bool) $this->order,
            'not' => !$this->order,
            'identical' => $this->order === null,
            'not identical' => null !== $this->order,
            'is_null' => is_null($this->order),
            'coalesce' => (bool) ($this->order ?? $this->count),
            'coalesce identical' => ($this->order ?? $this->label) === 'open',
            'isset' => isset($this->order),
            'empty' => empty($this->count),
            'zero' => $this->count === 0,
            'equal' => $this->count == 0,
            'not equal' => $this->order != 1,
            'more' => $this->count > 0,
            'less' => $this->order < 1,
            'more or equal' => 0 >= $this->count,
            'text' => $this->label === 'open',
            'equal text' => $this->label == 'paid',
            'equal null' => $this->count == null,
            'equal false' => $this->label == false,
            'and' => $this->order === null && $this->count === 0,
            'or' => $this->order || $this->count,
            'match' => match ($this->label) {
                'paid' => true,
                'open' => false,
            },
        };
        if ($isTrue) {
            yield $shop->ship();
        } else {
            yield $shop->refund();
        }
    }
}
