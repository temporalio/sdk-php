package main

import (
	"context"
	"crypto/aes"
	"crypto/cipher"
	"crypto/hmac"
	"crypto/sha256"
	"fmt"

	commonpb "go.temporal.io/api/common/v1"
	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/converter"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

const (
	keySeed  = "temporal-parity-key"
	keyID    = "parity-key-1"
	encoding = "binary/encrypted"
	ivLength = 16
	input    = "secret-input"
)

var key = sha256.Sum256([]byte(keySeed))

type sharedKeyCodec struct{}

func xorStream(iv, data []byte) []byte {
	block, err := aes.NewCipher(key[:])
	if err != nil {
		panic(err)
	}
	out := make([]byte, len(data))
	cipher.NewCTR(block, iv).XORKeyStream(out, data)
	return out
}

func (sharedKeyCodec) Encode(payloads []*commonpb.Payload) ([]*commonpb.Payload, error) {
	result := make([]*commonpb.Payload, len(payloads))
	for i, p := range payloads {
		mac := hmac.New(sha256.New, key[:])
		mac.Write(p.Data)
		iv := mac.Sum(nil)[:ivLength]
		result[i] = &commonpb.Payload{
			Metadata: map[string][]byte{
				"encoding":                     []byte(encoding),
				"encryption-key-id":            []byte(keyID),
				"encryption-original-encoding": p.Metadata["encoding"],
			},
			Data: append(append([]byte{}, iv...), xorStream(iv, p.Data)...),
		}
	}
	return result, nil
}

func (sharedKeyCodec) Decode(payloads []*commonpb.Payload) ([]*commonpb.Payload, error) {
	result := make([]*commonpb.Payload, len(payloads))
	for i, p := range payloads {
		if string(p.Metadata["encoding"]) != encoding {
			result[i] = p
			continue
		}
		if string(p.Metadata["encryption-key-id"]) != keyID {
			return nil, fmt.Errorf("unknown encryption key: %s", p.Metadata["encryption-key-id"])
		}
		result[i] = &commonpb.Payload{
			Metadata: map[string][]byte{"encoding": p.Metadata["encryption-original-encoding"]},
			Data:     xorStream(p.Data[:ivLength], p.Data[ivLength:]),
		}
	}
	return result, nil
}

func CodecSharedKeyWorkflow(ctx workflow.Context, value string) (string, error) {
	return value + ":processed", nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "codec-shared-key",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: CodecSharedKeyWorkflow, Name: "Parity_CodecSharedKey"},
		},
		DataConverter: converter.NewCodecDataConverter(converter.GetDefaultDataConverter(), sharedKeyCodec{}),
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_CodecSharedKey", input)
			if err != nil {
				return nil, err
			}
			var out string
			if err := run.Get(ctx, &out); err != nil {
				return nil, err
			}
			return out, nil
		},
		Expected: input + ":processed",
	})
}
